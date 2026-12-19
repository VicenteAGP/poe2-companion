//! Reduce el `data.json` oficial de GGG (https://github.com/grindinggear/poe2-skilltree-export)
//! al formato compacto que usa la app (`assets/tree.json`).
//!
//! Uso: cargo run --example trim_tree -- data.json assets/tree.json

use serde_json::{json, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("uso: trim_tree <data.json> <salida.json>");
        std::process::exit(2);
    }
    let raw: Value = serde_json::from_str(&std::fs::read_to_string(&args[1]).expect("leer entrada"))
        .expect("JSON inválido");
    let classes: Vec<Value> = raw["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .map(|c| json!(c["name"]))
        .collect();
    let mut nodes = Vec::new();
    let mut ids: Vec<&String> = raw["nodes"].as_object().expect("nodes").keys().collect();
    ids.sort();
    for key in ids {
        let n = &raw["nodes"][key];
        let Some(id) = n["skill"].as_u64() else { continue }; // el nodo "root" no tiene id
        let kind = if n.get("classStartIndex").is_some() {
            "start"
        } else if n["isKeystone"].as_bool() == Some(true) {
            "keystone"
        } else if n["isNotable"].as_bool() == Some(true) {
            "notable"
        } else if n["isJewelSocket"].as_bool() == Some(true) {
            "socket"
        } else if n["isMastery"].as_bool() == Some(true) {
            "mastery"
        } else {
            "small"
        };
        let out: Vec<u64> = n["out"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str()?.parse().ok()).collect())
            .unwrap_or_default();
        let mut o = json!({
            "i": id, "n": n["name"], "x": n["x"], "y": n["y"], "k": kind,
            "s": n["stats"], "o": out,
        });
        if let Some(a) = n.get("ascendancyId") {
            o["a"] = a.clone();
        }
        if let Some(c) = n.get("classStartIndex") {
            o["c"] = c.clone();
        }
        nodes.push(o);
    }
    let out = json!({ "classes": classes, "nodes": nodes });
    std::fs::write(&args[2], serde_json::to_string(&out).unwrap()).expect("escribir salida");
    println!("{} nodos", out["nodes"].as_array().unwrap().len());
}
