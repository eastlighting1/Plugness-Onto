//! D2 S4: named references resolve by role, before projection loses RDF identity.
use onto_graph::{Error,Graph,PLG,RDF,RDFS,Term,Triple,XSD};
use std::collections::{BTreeMap,BTreeSet};
fn role(predicate:&str)->Option<(&'static str,bool)>{Some(match predicate {
 "hasDomain"|"defaultDomain"|"inDomain"|"alarmDomain"=>("Domain",false),
 "hasClass"|"class"|"intentClassifyClass"=>("Class",false),
 "uses"|"limitsTools"|"delegateTool"|"appliesTo"=>("Tool",false),
 "policies"=>("Policy",true),"inPolicy"=>("Policy",false),
 "rulesOrdered"|"limitsDenyRules"=>("Rule",true),
 "shield"=>("Shield",false),"check"=>("Check",false),"budget"=>("Budget",false),"egress"=>("Egress",false),"knowledge"=>("Knowledge",false),"cache"=>("Cache",false),
 "delegateTo"|"linksTo"|"scope"|"inheritsFrom"|"keywordBlueprint"|"taskBlueprint"|"intentClassifyChoice"|"dispatchBlueprint"|"alarmBlueprint"=>("Blueprint",false),
 "forConnector"=>("Connector",false),"hasTool"=>("ConnectorTool",false),
 "policyExtension"|"checkExtension"|"backendExtension"|"serverExtension"=>("Extension",false),
 "briefFrom"=>("BriefTemplate",false),"enableInvariant"=>("Invariant",false),_=>return None})}
fn typed(graph:&Graph,node:&Term,role:&str)->bool {
 graph.contains(node,&format!("{RDF}type"),&Term::iri(format!("{PLG}{role}"))) ||
 (role=="BriefTemplate"&&graph.objects(node,&format!("{PLG}briefTemplate")).next().is_some()) ||
 (role=="Invariant"&&graph.contains(node,&format!("{RDF}type"),&Term::iri("http://www.w3.org/ns/shacl#NodeShape")))
}
fn name(graph:&Graph,node:&Term,role:&str)->Option<String>{
 if role=="Tool"{super::tool_name(graph,node).ok()}else{super::resource_name(node,if role=="BriefTemplate"{"Brief"}else{role}).ok()}
}
pub fn resolve(source:&Graph)->Result<Graph,Vec<Error>> {
 resolve_with_roles(source,source)
}
pub fn resolve_with_roles(source:&Graph,roles:&Graph)->Result<Graph,Vec<Error>> {
 let mut graph=source.clone();let mut errors=Vec::new();let mut indexes:BTreeMap<&str,BTreeMap<String,BTreeSet<Term>>>=BTreeMap::new();
 let nodes:BTreeSet<_>=roles.triples.iter().map(|t|t.subject.clone()).collect();
 for kind in ["Domain","Class","Tool","Policy","Rule","Shield","Check","Budget","Egress","Knowledge","Cache","Blueprint","Connector","ConnectorTool","Extension","BriefTemplate","Invariant"] {
  for node in &nodes {if typed(roles,node,kind){if let Some(name)=name(roles,node,kind){indexes.entry(kind).or_default().entry(name).or_default().insert(node.clone());}}}
 }
 for triple in &source.triples {
  let Some(predicate)=triple.predicate.strip_prefix(PLG) else {continue};let Some((expected,list))=role(predicate) else {continue};
  let refs:Vec<_>=if list {match source.list(&triple.object){Ok(items)=>{let mut cell=triple.object.clone();items.into_iter().map(|value|{let carrier=Triple{subject:cell.clone(),predicate:format!("{RDF}first"),object:value.clone()};let next_cell=source.objects(&cell,&format!("{RDF}rest")).next().cloned().expect("validated list");cell=next_cell;(carrier,value)}).collect()},Err(e)=>{errors.push(e);continue;}}}else{vec![(triple.clone(),triple.object.clone())]};
  for (carrier,value) in refs {
   if value==Term::iri(format!("{RDF}nil")){continue;}
   let candidates=indexes.get(expected);let mut resolved=None;
   let code=match &value {
    Term::Literal{value:name,datatype,language:None} if datatype==&format!("{XSD}string")=>match candidates.and_then(|m|m.get(name)){Some(nodes) if nodes.len()==1=>{resolved=nodes.iter().next().cloned();None},Some(_)=>Some("PLG-4002"),None=>Some(if expected=="Domain"{"PLG-4004"}else{"PLG-4001"})},
    _ if typed(roles,&value,expected)=>None,
    _ if predicate=="appliesTo"&&(value==Term::iri(format!("{PLG}Tool"))||roles.contains(&value,&format!("{RDFS}subClassOf"),&Term::iri(format!("{PLG}Tool"))))=>None,
    _ if predicate=="scope"&&(typed(roles,&value,"Project")||typed(roles,&value,"Domain"))=>None,
    _=>Some(if source.objects(&value,&format!("{RDF}type")).next().is_some(){"PLG-4003"}else if expected=="Domain"{"PLG-4004"}else{"PLG-4001"}),
   };
   if let Some(code)=code {let names:Vec<_>=candidates.into_iter().flat_map(|m|m.keys()).cloned().collect();let mut error=Error::new(code,format!("{predicate} reference {} requires {expected}; defined: {}",value.text(),names.join(", ")),0,0);if let Some(p)=source.positions.get(&carrier).or_else(||source.positions.get(triple)){error.file=Some(p.source.clone());error.line=p.line;error.column=p.column;}error.subject=triple.subject.as_iri().map(str::to_owned);errors.push(error);}
   if let Some(object)=resolved {graph.triples.remove(&carrier);graph.positions.remove(&carrier);graph.insert(Triple{object,..carrier.clone()},source.positions.get(&carrier).cloned());}
  }
 }
 if errors.is_empty(){Ok(graph)}else{Err(errors)}
}
#[cfg(test)]mod tests {use super::*;
fn parse(s:&str)->Graph{onto_graph::parse(format!("@prefix p:<{PLG}> . @prefix ex:<https://ex/> . {s}").as_bytes(),"test.ttl","https://ex/").unwrap()}
#[test]fn literal_reference_resolves_and_wrong_missing_and_ambiguous_are_distinct(){let g=parse("ex:b a p:Blueprint ; p:shield \"safe\" . ex:safe a p:Shield .");let r=resolve(&g).unwrap();assert!(r.contains(&Term::iri("https://ex/b"),&format!("{PLG}shield"),&Term::iri("https://ex/safe")));
 assert_eq!(resolve(&parse("ex:b p:shield ex:missing .")).unwrap_err()[0].code,"PLG-4001");assert_eq!(resolve(&parse("ex:b p:shield ex:policy . ex:policy a p:Policy .")).unwrap_err()[0].code,"PLG-4003");
 assert_eq!(resolve(&parse("ex:b p:uses \"Read\" . ex:a a p:Tool ; p:toolName \"Read\" . ex:c a p:Tool ; p:toolName \"Read\" .")).unwrap_err()[0].code,"PLG-4002");
}}
