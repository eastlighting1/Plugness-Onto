use crate::{error, literal, one};
use onto_graph::{Error, Graph, Term};
use serde_json::{Map, Value, json};
pub fn condition(graph: &Graph, node: &Term) -> Result<Value, Error> {
    walk(graph, node, 0, &mut 0)
}
fn matcher(g: &Graph, n: &Term) -> Result<Value, Error> {
    let mut m = Map::new();
    for (term, key) in [
        ("equals", "equals"),
        ("oneOf", "in"),
        ("glob", "glob"),
        ("matches", "matches"),
    ] {
        if let Some(v) = one(g, n, term)? {
            m.insert(
                key.into(),
                if term == "oneOf" {
                    Value::Array(g.list(&v)?.iter().map(literal).collect::<Result<_, _>>()?)
                } else {
                    literal(&v)?
                },
            );
        }
    }
    if m.len() != 1 {
        return Err(error(
            "PLG-3107",
            "value matcher needs exactly one alternative",
        ));
    }
    Ok(Value::Object(m))
}
fn walk(g: &Graph, n: &Term, depth: usize, count: &mut usize) -> Result<Value, Error> {
    *count += 1;
    if depth > 8 || *count > 256 {
        return Err(error("PLG-3107", "condition limit exceeded"));
    }
    let mut out = Map::new();
    for key in ["argv", "path", "url", "arg", "all", "any", "not"] {
        let Some(v) = one(g, n, key)? else {
            continue;
        };
        let value=match key{
    "all"|"any"=>Value::Array(g.list(&v)?.iter().map(|n|walk(g,n,depth+1,count)).collect::<Result<_,_>>()?),
    "not"=>walk(g,&v,depth+1,count)?,
    "argv"=>Value::Array(g.list(&v)?.iter().map(|t|if matches!(t,Term::Literal{..}){literal(t)}else{let head=one(g,t,"anyOf")?.ok_or_else(||error("PLG-3107","argv token missing anyOf"))?;Ok(json!({"any":g.list(&head)?.iter().map(literal).collect::<Result<Vec<_>,_>>()?}))}).collect::<Result<_,_>>()?),
    "path"=>{let mut m=Map::new();if let Some(t)=one(g,&v,"within")?{m.insert("within".into(),literal(&t)?);}
if let Some(t)=one(g,&v,"globs")?{m.insert("glob".into(),Value::Array(g.list(&t)?.iter().map(literal).collect::<Result<_,_>>()?));}
if m.len()!=1{return Err(error("PLG-3107","path requires exactly within or globs"));}Value::Object(m)},
    "url"=>{let mut m=Map::new();for (term,key)in[("scheme","scheme"),("host","host"),("port","port"),("urlPath","path")]{if let Some(t)=one(g,&v,term)?{m.insert(key.into(),matcher(g,&t)?);}}
if m.is_empty(){return Err(error("PLG-3107","empty URL condition"));}Value::Object(m)},
    "arg"=>{let mut m=matcher(g,&v)?;m["pointer"]=literal(&one(g,&v,"pointer")?.ok_or_else(||error("PLG-3105","arg pointer required"))?)?;m},_=>unreachable!()};
        out.insert(key.into(), value);
    }
    if out.len() != 1 {
        return Err(error("PLG-3107", "condition needs exactly one alternative"));
    }
    Ok(Value::Object(out))
}
