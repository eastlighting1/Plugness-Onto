//! Parse normative fixture documents without invoking merge, rules or compilation.
use serde_json::{Value,json};
fn value(node:&iac_syntax::Node)->Value {match &node.value {
 iac_syntax::Value::Scalar(s)=>match s.kind {iac_syntax::ScalarKind::Null=>Value::Null,iac_syntax::ScalarKind::Boolean(b)=>json!(b),iac_syntax::ScalarKind::Integer(i)=>json!(i),_=>json!(s.text)},
 iac_syntax::Value::Sequence(a)=>Value::Array(a.iter().map(value).collect()),
 iac_syntax::Value::Mapping(m)=>Value::Object(m.iter().map(|(k,v)|(iac_model::scalar_text(k).unwrap().to_owned(),value(v))).collect())}}
fn main(){let mut rows=Vec::new();for file in std::env::args().skip(1){let parsed=iac_syntax::parse(&std::fs::read(&file).unwrap());assert!(parsed.is_valid(),"{file}: {:?}",parsed.diagnostics);rows.push(json!({"path":file,"documents":parsed.documents.iter().map(value).collect::<Vec<_>>()}));}println!("{}",json!(rows));}
