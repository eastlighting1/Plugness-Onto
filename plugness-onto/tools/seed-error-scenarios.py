"""Native authoring failures with independent pinned diagnostic multisets."""
import json,re
from pathlib import Path
root=Path(__file__).resolve().parents[2]
Y='''apiVersion: plugness/v1alpha1
kind: Project
metadata: {name: demo}
spec:
  domains: [{id: main, paths: ["."]}]
  default_domain: main
  classes: {standard: {model: m, max_turns: 20}}
---
apiVersion: plugness/v1alpha1
kind: Blueprint
metadata: {name: worker}
spec: {instructions: "Complete the task.", tools: [Read]}
'''
O='''@prefix ex: <https://example.org/demo#> .
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
ex:demo a plg:Project ; plg:hasDomain ex:main ; plg:defaultDomain ex:main ; plg:hasClass ex:standard .
ex:main a plg:Domain ; plg:domainPath "." .
ex:standard a plg:Class ; plg:model "m" ; plg:maxTurns 20 .
ex:worker a plg:Blueprint ; plg:instructions "Complete the task." ; plg:uses ex:Read .
ex:Read a plg:ReadTool ; plg:toolName "Read" .
'''
cases={
'err-load-outside-root':({'yaml':{'plugness.yaml':Y.replace('  domains:', '  include: ["../outside.yaml"]\n  domains:')},'onto':{'plugness.onto.ttl':O+'ex:demo plg:include "../outside.ttl" .\n'}},['PLG-1002']),
'err-pack-no-version':({'yaml':{'plugness.yaml':Y.replace('  domains:','  use: [plugness:pack/starter]\n  domains:')}},['PLG-1101']),
'err-remote-import':({'onto':{'plugness.onto.ttl':O+'ex:demo owl:imports <https://example.org/unknown> .\n'}},['PLG-1402']),
'err-yaml-forbidden':({'yaml':{'plugness.yaml':Y.replace('spec:\n','spec: &anchor\n',1)}},['PLG-2002']),
'err-duplicate-key':({'yaml':{'plugness.yaml':Y.replace('  default_domain: main','  default_domain: main\n  default_domain: main')}},['PLG-2001']),
'err-turtle-syntax':({'onto':{'plugness.onto.ttl':O+'ex:bad plg:purpose "missing terminator"\n'}},['PLG-2101']),
'err-unknown-key':({'yaml':{'plugness.yaml':Y.replace('tools: [Read]','tols: [Read]')+'---\napiVersion: plugness/v1alpha1\nkind: Policy\nmetadata: {name: bad}\nspec: {rules: [], default: allow}\n'},'onto':{'plugness.onto.ttl':O+'ex:worker plg:tols ex:Read . ex:bad a plg:Policy ; plg:default plg:Allow .\n'}},['PLG-3104','PLG-3104']),
'err-schema-types':({'yaml':{'plugness.yaml':Y.replace('max_turns: 20','max_turns: "ten"')}},['PLG-3106']),
'err-shape-violation':({'onto':{'plugness.onto.ttl':O.replace('plg:instructions "Complete the task." ; ','')+'[] a plg:Policy .\n'}},['PLG-3202']),
'err-user-invariant':({'onto':{'plugness.onto.ttl':O+'ex:demo plg:enableInvariant ex:mandatoryBudget . ex:mandatoryBudget a plg:Invariant ; sh:targetClass plg:Blueprint ; sh:property [ sh:path plg:budget ; sh:minCount 1 ] .\n'}},['PLG-3203']),
'err-unsupported-construct':({'onto':{'plugness.onto.ttl':O+'ex:target rdfs:subClassOf plg:Tool ; owl:unionOf ( plg:ReadTool plg:ShellTool ) . ex:rule a plg:Rule ; plg:appliesTo ex:target ; plg:decide plg:Deny .\n'}},['PLG-5202']),
'err-derivation-conflict':({'onto':{'plugness.onto.ttl':O+'ex:left rdfs:subPropertyOf plg:fenceFs . ex:right rdfs:subPropertyOf plg:fenceFs . ex:worker ex:left "read_only" ; ex:right "workcell" .\n'}},['PLG-5203']),
'err-missing-reference':({'yaml':{'plugness.yaml':Y.replace('tools: [Read]','tools: [Read], policy: [nope]')},'onto':{'plugness.onto.ttl':O+'ex:worker plg:policies ( ex:nope ) .\n'}},['PLG-4001']),
'err-domain-undeclared':({'yaml':{'plugness.yaml':Y.replace('tools: [Read]','tools: [Read], domains: [billing]')},'onto':{'plugness.onto.ttl':O+'ex:worker plg:inDomain ex:billing .\n'}},['PLG-4004']),
'err-merge-type':({'yaml':{'plugness.yaml':Y.replace('tools: [Read]','use: [plugness:pack/readonly@1], tools: {bad: Read}')}},['PLG-5001']),
'err-rule-conflict':({'yaml':{'plugness.yaml':Y.replace('tools: [Read]','tools: [Read], rules: [{id: first, when: before_tool, apply: {guardrails: {web: on}}}, {id: second, when: before_tool, apply: {guardrails: {web: off}}}]')}},['PLG-5003']),
}
text=(root/'docs/design/SRS-Annexes/F-verification-specification.md').read_text(encoding='utf-8')
variants={}
def variant(parent,label,frontend,content,codes):
    name=parent+'--'+label;variants.setdefault(parent,[]).append(name);cases[name]=({frontend:{'plugness.yaml' if frontend=='yaml' else 'plugness.onto.ttl':content}},codes)
variant('err-pack-no-version','unknown-version','yaml',Y.replace('  domains:','  use: [plugness:pack/starter@9]\n  domains:'),['PLG-1103'])
variant('err-pack-no-version','unknown-name','yaml',Y.replace('  domains:','  use: [plugness:pack/nosuch@1]\n  domains:'),['PLG-1102'])
variant('err-remote-import','remote-use','onto',O+'ex:demo plg:use ( <https://example.org/remote-profile> ) .\n',['PLG-1401'])
variant('err-yaml-forbidden','tag','yaml',Y.replace('model: m','model: !!str m'),['PLG-2003'])
variant('err-yaml-forbidden','merge','yaml',Y.replace('  default_domain: main','  <<: {default_domain: main}'),['PLG-2004'])
variant('err-duplicate-key','syntax','yaml',Y+'bad: [\n',['PLG-2005'])
variant('err-duplicate-key','depth','yaml','a: '+('['*66)+'0'+(']'*66)+'\n',['PLG-2006'])
variant('err-duplicate-key','utf8','yaml',b'bad: \xff\n',['PLG-2007'])
variant('err-schema-types','required','yaml',Y.replace('instructions: "Complete the task.", ',''),['PLG-3105'])
variant('err-schema-types','range','yaml',Y.replace('max_turns: 20','max_turns: 0'),['PLG-3107'])
variant('err-schema-types','name','yaml',Y.replace('name: worker','name: My_Agent'),['PLG-3108'])
variant('err-schema-types','duplicate','yaml',Y+'---\napiVersion: plugness/v1alpha1\nkind: Blueprint\nmetadata: {name: worker}\nspec: {instructions: "Duplicate."}\n',['PLG-3109'])
variant('err-schema-types','enum','yaml',Y.replace('tools: [Read]','tools: [Read], fence: {fs: everything}'),['PLG-3111'])
variant('err-shape-violation','required','onto',O.replace('plg:instructions "Complete the task." ; ',''),['PLG-3105'])
variant('err-merge-type','scalar-append','yaml',Y.replace('instructions: "Complete the task."','instructions: {$append: [bad]}'),['PLG-5002'])
for name,(sources,codes) in cases.items():
  parent=name.split('--')[0];block=text.split('**SC-'+parent+'**',1)[1].split('**SC-',1)[0]
  for frontend,files in sources.items():
    repo='plugness-iac' if frontend=='yaml' else 'plugness-onto'
    for filename,content in files.items():
      path=root/'conformance'/{'plugness-iac':'yaml','plugness-onto':'onto'}[repo]/'scenarios'/name/filename;path.parent.mkdir(parents=True,exist_ok=True)
      if isinstance(content,bytes):path.write_bytes(content)
      else:path.write_text(content,encoding='utf-8',newline='\n')
  manifest={'id':'SC-'+name,'expect':'diagnostics','frontends':list(sources),'kinds':['Project','Blueprint'],'components':['RBL'],'verifies':sorted(set(re.findall(r'(?:FR|DR|RS|IR)-[A-Z0-9-]+',block))),'milestone':'M7','compareLocation':False,'variants':[]}
  if len(sources)==1:manifest['reason']='The native authoring syntax is frontend-specific; corresponding core meaning is covered by the normalized resource and condition tests.'
  manifest['variants']=['SC-'+v for v in variants.get(name,[])]
  if parent!=name:manifest['parentScenario']='SC-'+parent
  target=root/'conformance/scenarios'/name;target.mkdir(parents=True,exist_ok=True)
  (target/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8');(target/'expected.diagnostics.json').write_text(json.dumps(sorted(c+':error' for c in codes),indent=2)+'\n',encoding='utf-8');(target/'intent.md').write_text('# SC-'+name+'\n'+block,encoding='utf-8')
  print(name,'authored')
