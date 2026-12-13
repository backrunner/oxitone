//! Safe zero-Python Pickle v2–v5 bytecode reader for PyTorch tensor metadata.

use std::collections::HashMap;

use crate::metal::{StemError, StemResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageKind {
    F32,
    F64,
    F16,
    BF16,
    Other(usize),
}

impl StorageKind {
    pub fn from_class_name(name: &str) -> Self {
        match name {
            "FloatStorage" => Self::F32,
            "DoubleStorage" => Self::F64,
            "HalfStorage" => Self::F16,
            "BFloat16Storage" => Self::BF16,
            "LongStorage" => Self::Other(8),
            "IntStorage" => Self::Other(4),
            "ShortStorage" => Self::Other(2),
            _ => Self::Other(1),
        }
    }

    pub fn elem_bytes(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::F64 => 8,
            Self::F16 | Self::BF16 => 2,
            Self::Other(n) => n,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CkptTensorDesc {
    pub storage_key: String,
    pub storage_kind: StorageKind,
    pub storage_offset: usize,
    pub shape: Vec<usize>,
    pub stride: Vec<usize>,
}

#[derive(Clone)]
pub(super) enum PVal {
    Mark,
    None,
    Bool,
    Int(i64),
    Float,
    Str(String),
    Tuple(Vec<PVal>),
    List(Vec<PVal>),
    Dict(Vec<(String, PVal)>),
    Global(String, String),
    StorageRef(StorageKind, String),
    Tensor(CkptTensorDesc),
    Dummy,
}

impl PVal {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_usize(&self) -> Option<usize> {
        match self {
            Self::Int(v) if *v >= 0 => Some(*v as usize),
            _ => None,
        }
    }

    pub fn as_usize_vec(&self) -> Option<Vec<usize>> {
        match self {
            Self::Tuple(items) | Self::List(items) => items.iter().map(Self::as_usize).collect(),
            _ => None,
        }
    }
}

fn pop_to_mark(stack: &mut Vec<PVal>) -> StemResult<Vec<PVal>> {
    let pos = stack
        .iter()
        .rposition(|v| matches!(v, PVal::Mark))
        .ok_or_else(|| StemError::Weights("Pickle stack missing MARK".into()))?;
    let items = stack.drain(pos + 1..).collect();
    stack.pop();
    Ok(items)
}

fn apply_reduce(func: PVal, args: PVal) -> PVal {
    let arg_list = match args {
        PVal::Tuple(v) => v,
        _ => Vec::new(),
    };
    match func {
        PVal::Global(ref m, ref n) if m == "collections" && n == "OrderedDict" => {
            if let Some(PVal::List(pairs)) = arg_list.into_iter().next() {
                let mut dict = Vec::with_capacity(pairs.len());
                for item in pairs {
                    if let PVal::Tuple(mut kv) = item {
                        if kv.len() == 2 {
                            let v = kv.pop().unwrap();
                            if let Some(k) = kv.pop().unwrap().as_str() {
                                dict.push((k.to_string(), v));
                            }
                        }
                    }
                }
                return PVal::Dict(dict);
            }
            PVal::Dict(Vec::new())
        }
        PVal::Global(_, ref n) if n == "_rebuild_tensor_v2" || n == "_rebuild_tensor" => {
            if arg_list.len() >= 4 {
                if let PVal::StorageRef(kind, ref key) = arg_list[0] {
                    return PVal::Tensor(CkptTensorDesc {
                        storage_key: key.clone(),
                        storage_kind: kind,
                        storage_offset: arg_list[1].as_usize().unwrap_or(0),
                        shape: arg_list[2].as_usize_vec().unwrap_or_default(),
                        stride: arg_list[3].as_usize_vec().unwrap_or_default(),
                    });
                }
            }
            PVal::Dummy
        }
        PVal::Global(_, ref n)
            if n == "_rebuild_parameter" || n == "_rebuild_parameter_with_state" =>
        {
            arg_list.into_iter().next().unwrap_or(PVal::Dummy)
        }
        PVal::Dict(d) => PVal::Dict(d),
        _ => PVal::Dummy,
    }
}

fn resolve_persid(pid: PVal) -> PVal {
    if let PVal::Tuple(items) = pid {
        if items.len() >= 3 && items[0].as_str() == Some("storage") {
            let kind = match &items[1] {
                PVal::Global(_, name) | PVal::Str(name) => StorageKind::from_class_name(name),
                _ => StorageKind::F32,
            };
            if let Some(key) = items[2].as_str() {
                return PVal::StorageRef(kind, key.to_string());
            }
        }
    }
    PVal::Dummy
}

fn read_line<'a>(buf: &'a [u8], cur: &mut usize) -> StemResult<&'a str> {
    let rel = buf[*cur..]
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| StemError::Weights("Unterminated pickle line".into()))?;
    let s = std::str::from_utf8(&buf[*cur..*cur + rel])
        .map_err(|e| StemError::Weights(format!("Pickle UTF-8 error: {e}")))?;
    *cur += rel + 1;
    Ok(s.trim_end_matches('\r'))
}

pub(super) fn parse_pickle_root(buf: &[u8]) -> StemResult<PVal> {
    let mut cur = 0usize;
    let mut stack: Vec<PVal> = Vec::with_capacity(64);
    let mut memo: HashMap<u32, PVal> = HashMap::new();
    let mut next_memo_id: u32 = 0;

    while cur < buf.len() {
        let op = buf[cur];
        cur += 1;
        match op {
            0x80 => cur += 1,
            0x95 => cur += 8,
            b'.' => {
                return stack
                    .pop()
                    .ok_or_else(|| StemError::Weights("Empty stack".into()))
            }
            b'(' => stack.push(PVal::Mark),
            b'N' => stack.push(PVal::None),
            0x88 => stack.push(PVal::Bool),
            0x89 => stack.push(PVal::Bool),
            b'K' => {
                stack.push(PVal::Int(buf[cur] as i64));
                cur += 1;
            }
            b'M' => {
                stack.push(PVal::Int(
                    u16::from_le_bytes([buf[cur], buf[cur + 1]]) as i64
                ));
                cur += 2;
            }
            b'J' => {
                stack.push(PVal::Int(
                    i32::from_le_bytes(buf[cur..cur + 4].try_into().unwrap()) as i64,
                ));
                cur += 4;
            }
            b'I' | b'L' => {
                let s = read_line(buf, &mut cur)?.trim_end_matches('L');
                stack.push(PVal::Int(s.parse::<i64>().unwrap_or(0)));
            }
            0x8a => {
                let n = buf[cur] as usize;
                cur += 1;
                let mut val: i64 = 0;
                for i in 0..n.min(8) {
                    val |= (buf[cur + i] as i64) << (i * 8);
                }
                cur += n;
                stack.push(PVal::Int(val));
            }
            0x8b => {
                let n = u32::from_le_bytes(buf[cur..cur + 4].try_into().unwrap()) as usize;
                cur += 4 + n;
                stack.push(PVal::Int(0));
            }
            b'G' => {
                stack.push(PVal::Float);
                cur += 8;
            }
            b'X' | b'B' => {
                let n = u32::from_le_bytes(buf[cur..cur + 4].try_into().unwrap()) as usize;
                cur += 4;
                stack.push(PVal::Str(
                    String::from_utf8_lossy(&buf[cur..cur + n]).into_owned(),
                ));
                cur += n;
            }
            0x8c | b'U' | b'C' => {
                let n = buf[cur] as usize;
                cur += 1;
                stack.push(PVal::Str(
                    String::from_utf8_lossy(&buf[cur..cur + n]).into_owned(),
                ));
                cur += n;
            }
            0x8d => {
                let n = u64::from_le_bytes(buf[cur..cur + 8].try_into().unwrap()) as usize;
                cur += 8;
                stack.push(PVal::Str(
                    String::from_utf8_lossy(&buf[cur..cur + n]).into_owned(),
                ));
                cur += n;
            }
            b')' => stack.push(PVal::Tuple(Vec::new())),
            b't' => {
                let items = pop_to_mark(&mut stack)?;
                stack.push(PVal::Tuple(items));
            }
            0x85 => {
                let a = stack.pop().unwrap_or(PVal::None);
                stack.push(PVal::Tuple(vec![a]));
            }
            0x86 => {
                let b = stack.pop().unwrap_or(PVal::None);
                let a = stack.pop().unwrap_or(PVal::None);
                stack.push(PVal::Tuple(vec![a, b]));
            }
            0x87 => {
                let c = stack.pop().unwrap_or(PVal::None);
                let b = stack.pop().unwrap_or(PVal::None);
                let a = stack.pop().unwrap_or(PVal::None);
                stack.push(PVal::Tuple(vec![a, b, c]));
            }
            b']' => stack.push(PVal::List(Vec::new())),
            b'l' => {
                let items = pop_to_mark(&mut stack)?;
                stack.push(PVal::List(items));
            }
            b'a' => {
                let item = stack.pop().unwrap_or(PVal::None);
                if let Some(PVal::List(list)) = stack.last_mut() {
                    list.push(item);
                }
            }
            b'e' => {
                let items = pop_to_mark(&mut stack)?;
                if let Some(PVal::List(list)) = stack.last_mut() {
                    list.extend(items);
                }
            }
            b'}' => stack.push(PVal::Dict(Vec::new())),
            b'd' => {
                let items = pop_to_mark(&mut stack)?;
                let mut dict = Vec::with_capacity(items.len() / 2);
                let mut it = items.into_iter();
                while let (Some(k), Some(v)) = (it.next(), it.next()) {
                    if let Some(ks) = k.as_str() {
                        dict.push((ks.to_string(), v));
                    }
                }
                stack.push(PVal::Dict(dict));
            }
            b's' => {
                let v = stack.pop().unwrap_or(PVal::None);
                let k = stack.pop().unwrap_or(PVal::None);
                if let (Some(PVal::Dict(dict)), Some(ks)) = (stack.last_mut(), k.as_str()) {
                    dict.push((ks.to_string(), v));
                }
            }
            b'u' => {
                let items = pop_to_mark(&mut stack)?;
                if let Some(PVal::Dict(dict)) = stack.last_mut() {
                    let mut it = items.into_iter();
                    while let (Some(k), Some(v)) = (it.next(), it.next()) {
                        if let Some(ks) = k.as_str() {
                            dict.push((ks.to_string(), v));
                        }
                    }
                }
            }
            b'c' => {
                let m = read_line(buf, &mut cur)?.to_string();
                let n = read_line(buf, &mut cur)?.to_string();
                stack.push(PVal::Global(m, n));
            }
            0x93 => {
                let n = stack
                    .pop()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default();
                let m = stack
                    .pop()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default();
                stack.push(PVal::Global(m, n));
            }
            b'q' => {
                let idx = buf[cur] as u32;
                cur += 1;
                if let Some(top) = stack.last().cloned() {
                    memo.insert(idx, top);
                    next_memo_id = next_memo_id.max(idx + 1);
                }
            }
            b'r' => {
                let idx = u32::from_le_bytes(buf[cur..cur + 4].try_into().unwrap());
                cur += 4;
                if let Some(top) = stack.last().cloned() {
                    memo.insert(idx, top);
                    next_memo_id = next_memo_id.max(idx + 1);
                }
            }
            0x94 => {
                if let Some(top) = stack.last().cloned() {
                    memo.insert(next_memo_id, top);
                    next_memo_id += 1;
                }
            }
            b'h' => {
                stack.push(memo.get(&(buf[cur] as u32)).cloned().unwrap_or(PVal::Dummy));
                cur += 1;
            }
            b'j' => {
                let idx = u32::from_le_bytes(buf[cur..cur + 4].try_into().unwrap());
                cur += 4;
                stack.push(memo.get(&idx).cloned().unwrap_or(PVal::Dummy));
            }
            b'R' => {
                let args = stack.pop().unwrap_or(PVal::None);
                let func = stack.pop().unwrap_or(PVal::None);
                stack.push(apply_reduce(func, args));
            }
            0x81 | 0x92 => {
                if op == 0x92 {
                    let _ = stack.pop();
                }
                let _ = stack.pop();
                let _ = stack.pop();
                stack.push(PVal::Dummy);
            }
            b'b' => {
                let state = stack.pop().unwrap_or(PVal::None);
                let target = stack.pop().unwrap_or(PVal::Dummy);
                if let (PVal::Dict(mut d), PVal::Dict(extra)) = (target.clone(), state) {
                    d.extend(extra);
                    stack.push(PVal::Dict(d));
                } else {
                    stack.push(target);
                }
            }
            b'Q' => {
                let pid = stack.pop().unwrap_or(PVal::None);
                stack.push(resolve_persid(pid));
            }
            b'P' => {
                let line = read_line(buf, &mut cur)?.to_string();
                stack.push(PVal::StorageRef(StorageKind::F32, line));
            }
            other => {
                return Err(StemError::Weights(format!(
                    "Unsupported pickle opcode 0x{other:02x} at byte {cur}"
                )));
            }
        }
    }
    Err(StemError::Weights(
        "Unexpected EOF before pickle STOP".into(),
    ))
}
