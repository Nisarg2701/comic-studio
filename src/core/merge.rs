use super::put;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// The result of putting two people's edits together. `clashes` holds what the other side wrote wherever
/// both changed the same thing; `mine` was kept there.
pub struct Merged {
    pub value: Value,
    pub clashes: Vec<String>,
}

/// Combines `mine` and `theirs`, both made from `base`. Objects merge key by key and lists of objects with an
/// `id` merge item by item, so edits to different beats, or different fields of one beat, all survive.
/// Something one side deleted and the other changed is kept.
pub fn merge(base: &Value, mine: &Value, theirs: &Value) -> Merged {
    let mut clashes = vec![];
    let value = join3(base, mine, theirs, "", &mut clashes);
    Merged { value, clashes }
}

type Index<'a> = HashMap<&'a str, usize>;

/// The ids of a list whose items all have a different one; otherwise `None`.
fn ids_of(v: &Value) -> Option<(Vec<&str>, Index<'_>)> {
    let mut out = vec![];
    let mut seen = HashMap::new();
    for (i, x) in v.as_array()?.iter().enumerate() {
        let k = x.get("id")?.as_str().filter(|k| !k.is_empty())?;
        if seen.insert(k, i).is_some() {
            return None;
        }
        out.push(k);
    }
    Some((out, seen))
}

fn join3(base: &Value, mine: &Value, theirs: &Value, path: &str, clashes: &mut Vec<String>) -> Value {
    if mine == theirs || base == theirs {
        return mine.clone();
    }
    if base == mine {
        return theirs.clone();
    }
    if let (Value::Object(b), Value::Object(m), Value::Object(t)) = (base, mine, theirs) {
        return join_objects(b, m, t, path, clashes);
    }
    if let (Some(b), Some(m), Some(t)) = (ids_of(base), ids_of(mine), ids_of(theirs)) {
        return join_lists([base, mine, theirs], [b, m, t], path, clashes);
    }
    clashes.push(format!("{path}: {theirs}"));
    mine.clone()
}

fn join_objects(base: &Map<String, Value>, mine: &Map<String, Value>, theirs: &Map<String, Value>, path: &str, clashes: &mut Vec<String>) -> Value {
    let mut out = Map::new();
    let at = |m: &'_ Map<String, Value>, k: &str| m.get(k).cloned().unwrap_or(Value::Null);
    for k in mine.keys().chain(theirs.keys().filter(|k| !mine.contains_key(*k))) {
        let v = join3(&at(base, k), &at(mine, k), &at(theirs, k), &format!("{path}/{k}"), clashes);
        if !v.is_null() {
            out.insert(k.clone(), v);
        }
    }
    Value::Object(out)
}

fn join_lists(v: [&Value; 3], ids: [(Vec<&str>, Index); 3], path: &str, clashes: &mut Vec<String>) -> Value {
    let [(b, bi), (m, mi), (t, ti)] = &ids;
    // Whoever reordered decides the order; if both did, this side does.
    let lead_mine = !b.iter().filter(|k| mi.contains_key(*k)).eq(m.iter().filter(|k| bi.contains_key(*k)));
    let (first, second) = if lead_mine { (m, t) } else { (t, m) };
    let mut order = first.clone();
    for (i, k) in second.iter().enumerate() {
        if order.contains(k) {
            continue;
        }
        // A new item goes right after the item it followed on its own side.
        let at = if i == 0 { 0 } else { order.iter().position(|x| *x == second[i - 1]).map_or(order.len(), |p| p + 1) };
        put(&mut order, at, k);
    }
    let mut items = vec![];
    for k in order {
        let get = |n: usize, at: &Index| at.get(k).map(|i| &v[n][*i]);
        match (get(0, bi), get(1, mi), get(2, ti)) {
            (bv, Some(mv), Some(tv)) => items.push(join3(bv.unwrap_or(&Value::Null), mv, tv, &format!("{path}/{k}"), clashes)),
            // One side no longer has it: gone, unless the other side changed it or it is new there.
            (bv, Some(x), None) | (bv, None, Some(x)) if bv != Some(x) => items.push(x.clone()),
            _ => {}
        }
    }
    Value::Array(items)
}
