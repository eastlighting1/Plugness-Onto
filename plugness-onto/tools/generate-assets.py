"""Generate embedded ontology vocabulary and structural shape data from contracts.

The generated graph is loaded by the product, not merely a documentation index.
Existing semantic validators complement SHACL cardinality/closed-property data.
"""
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
rows = json.loads((ROOT / 'contracts/projection-fields.json').read_text(encoding='utf-8'))
vmap = json.loads((ROOT / 'contracts/vocab-map.json').read_text(encoding='utf-8'))
annex = (ROOT.parent / 'docs/design/SRS-Annexes/B-ir-and-resource-specification.md').read_text(encoding='utf-8')
components = {}
kind = None
for line in annex.splitlines():
    heading = re.match(r'### 3\.\d+ (\w+) ', line)
    if heading:
        kind = heading[1]
    cells = [c.strip().strip('`') for c in re.split(r'(?<!\\)\|', line)[1:-1]]
    if kind and len(cells) == 10 and cells[0].startswith('spec.'):
        components[(kind, cells[0])] = re.findall(r'\b[A-Z]{3}\b', cells[8])

defaults = dict(Project='DOM', Blueprint='BPT', Policy='POL', Shield='ISH', Brief='BRF', Check='OCK', Connector='PCN', Egress='EGR', Routes='RTR', Budget='BUD', Operations='DSC', Knowledge='KIX', Cache='RCH', Watch='WCH', Extension='RBL')
def component(kind,path):
    matches=[(len(p),cs) for (k,p),cs in components.items() if k==kind and cs and (path==p or path.startswith(p+'.') or path.startswith(p+'[]') or path.startswith(p+'{}'))]
    return max(matches,default=(0,[defaults.get(kind,'RBL')]))[1]
classes = {
 'core': 'Project Domain Blueprint Class Brief BriefTemplate BriefInstance Profile Fragment Instance Task Attempt Trail Ledger WorkingContext Fingerprint Reader Handle'.split(),
 'capability': 'Tool ReadTool MutatingTool ShellTool NetworkTool SecretBearingTool SpendingTool ConnectorTool Effect DataClass'.split(),
 'policy': 'Policy Rule Decision Condition ValueMatcher AnyToken'.split(),
 'enforcement': 'EnforcementLevel Host Achievement'.split(),
 'ops': 'Shield Check Connector Egress Routes Budget Operations Knowledge Cache Watch Extension Delegation SecretGrant Pattern Threshold CheckCommand ConnectorParam ConnectorTool Header QueryParam EnvEntry Route IntentRule HubRoute PriceModel DispatchPolicy KnowledgeSource Alarm'.split(),
}
d2=(ROOT.parent/'docs/design/SRS-Annexes/D2-ontology-frontend-specification.md').read_text(encoding='utf-8')
vo=[]
for line in d2.split('#### 4.1.3 Value object classes')[1].split('#### 4.1.4')[0].splitlines():
    cells=[c.strip() for c in re.split(r'(?<!\\)\|',line)[1:-1]]
    if len(cells)==4 and cells[0].startswith('`plg:'):
        name=cells[0].strip('`')[4:]; keys=re.findall(r'plg:(\w+)',cells[2]); links=re.findall(r'plg:(\w+)',cells[1])
        if keys:vo.append((name,keys[0],links,'element of' in cells[1]))
for name,_,_,_ in vo:
    if not any(name in c for c in classes.values()):classes['ops'].append(name)
extras = {
 'core': 'use include merge enableInvariant inDomain hasMember inheritsFrom groundedPolicyAt profileName profileVersion includesPack fragmentOf component irPath'.split(),
 'capability': 'toolName hasEffect touchesData impliesEffect impliesData toolRequiresEgress toolRequiresFence toolRequiresPolicy moreSensitiveThan sensitivityRank canEffect canTouch derivedRequiresEgress derivedRequiresFence derivedRequiresPolicy delegatesTo reaches canReachEffect ofConnector'.split(),
 'policy': 'appliesTo decide reason priority ruleId inPolicy scope match matchArgv matchPath stricterThan strictnessRank strictnessKey scopeResolved matchesTool'.split(),
 'enforcement': 'requires requiresEgress requiresFence requiresPolicy limitsRequiresEgress limitsRequiresFence limitsRequiresPolicy levelRank levelBelow achieves hostId level'.split(),
 'ops': [],
}
PLG = 'https://plugness.dev/onto/core#'
SHAPE = 'https://plugness.dev/onto/shapes#'
prefix = '@prefix plg: <'+PLG+'> .\n@prefix owl: <http://www.w3.org/2002/07/owl#> .\n@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n'
props = defaultdict(lambda: {'paths': set(), 'components': set(), 'module': 'ops', 'types': set()})
for row in rows:
    for term in row['terms']:
        p = props[term]
        p['types'].add('ObjectProperty' if row['termKind'] in ('OP', 'LP') else 'DatatypeProperty')
        for path in row['paths']:
            p['paths'].add(row['kind']+'.'+path)
            p['components'].update(component(row['kind'],path))
        p['module'] = next((m for m, cs in classes.items() if row['kind'] in cs), 'ops')
for path, terms in vmap.items():
    kind, field = path.split('.',1)
    for term in terms:
        p=props[term];p['paths'].add(path);p['components'].update(component(kind,field))
for module, terms in extras.items():
    for term in terms:
        p=props[term];p['module']=module
        if not p['paths']:p['paths'].add('ontology.'+term)
        if not p['components']:p['components'].add({'core':'RBL','capability':'TPT','policy':'POL','enforcement':'FNC','ops':'RBL'}[module])
outputs = {}
for module, cs in classes.items():
    lines=[prefix, f'<https://plugness.dev/onto/plg-{module}> a owl:Ontology ; owl:versionInfo "1" .', '']
    lines += [f'plg:{c} a owl:Class .' for c in cs]
    for name,p in sorted(props.items()):
        if p['module'] != module:continue
        typ = next(iter(p['types'])) if len(p['types'])==1 else 'AnnotationProperty' if name in ('component','irPath') else 'ObjectProperty'
        lines += [f'plg:{name} a owl:{typ} ;', '    plg:component '+', '.join(json.dumps(s) for s in sorted(p['components']))+' ;', '    plg:irPath '+', '.join(json.dumps(s) for s in sorted(p['paths']))+' .']
    outputs[f'vocabulary/plg-{module}.ttl']='\n'.join(lines)+'\n'

# Exact predicate cardinality constraints are executable shape data. Custom
# namespace-closed/list/value/conditional checks retain their existing code.
groups = defaultdict(list)
for kind in defaults:
    group='core' if kind in classes['core'] else 'policy' if kind=='Policy' else 'ops'
    lines=[f'shp:{kind} a sh:NodeShape ; sh:targetClass plg:{kind} ;', '    sh:closed true ;']
    properties=[]
    for row in rows:
        if row['kind']!=kind or len(row['terms'])!=1 or not any('[]' not in p and '{}' not in p for p in row['paths']):continue
        term=row['terms'][0]; constraints=[f'sh:path plg:{term}']
        if row['card']=='1' and 'default' not in row['notes'].lower():constraints.append('sh:minCount 1')
        if row['card'] in ('1','0..1'):constraints.append('sh:maxCount 1')
        constraints.append('sh:message '+json.dumps(kind+'.'+row['paths'][0]))
        properties.append('    sh:property [ '+' ; '.join(constraints)+' ]')
    lines += [p+' ;' for p in properties]
    lines[-1]=lines[-1].removesuffix(' ;')+' .'
    groups[group].append('\n'.join(lines))
for group,shapes in groups.items():
    header=prefix+f'@prefix shp: <{SHAPE}> .\n@prefix sh: <http://www.w3.org/ns/shacl#> .\n'
    outputs[f'shapes/{group}.shapes.ttl']=header+'\n\n'+'\n\n'.join(shapes)+'\n'
for name,key,links,is_list in vo:
    # Source targets are explicit classes or the normative owner property range.
    block=f'\nshp:{name} a sh:NodeShape ; sh:targetClass plg:{name} ;\n'
    if links:block+='    plg:structural'+('ListOwner' if is_list else 'Owner')+' '+', '.join('plg:'+v for v in links)+' ;\n'
    block+=f'    sh:property [ sh:path plg:{key} ; sh:minCount 1 ; sh:maxCount 1 ] .\n'
    outputs['shapes/ops.shapes.ttl']+=block

# Preserve every normative catalogue IRI, including checks executed by the
# bounded list/identity/projection validators rather than scalar SHACL paths.
existing=set(defaults)|{name for name,_,_,_ in vo}
catalogue=d2.split('### 5.3 Shape catalogue')[1].split('Example (non-normative)')[0]
for line in catalogue.splitlines():
    cells=[c.strip() for c in re.split(r'(?<!\\)\|',line)[1:-1]]
    if len(cells)!=5 or not cells[0].startswith('`shp:'):continue
    name=cells[0].strip('`')[4:]
    if name in existing:continue
    targets=re.findall(r'plg:(\w+)',cells[1])
    block=f'\nshp:{name} a sh:NodeShape ;\n    sh:message '+json.dumps(cells[2])
    if targets:block+=' ;\n    sh:targetClass '+', '.join('plg:'+t for t in targets)
    for predicate in {'Class':['model','maxTurns'],'Rule':['appliesTo','decide'],'Fragment':['fragmentOf']}.get(name,[]):
        block+=f' ;\n    sh:property [ sh:path plg:{predicate} ; sh:minCount 1'+('' if predicate=='appliesTo' else ' ; sh:maxCount 1')+' ]'
    outputs['shapes/policy.shapes.ttl' if name in ('Rule','Condition') else 'shapes/core.shapes.ttl']+=block+' .\n'

for name,content in outputs.items():
    path=ROOT.parent/'spec/onto'/name
    if '--check' in sys.argv:
        assert path.read_text(encoding='utf-8')==content, name+' drift'
    else:
        path.parent.mkdir(parents=True,exist_ok=True);path.write_text(content,encoding='utf-8',newline='\n')
print(json.dumps({'files':len(outputs),'vocabulary_properties':len(props),'shapes':len(defaults),'checked':'--check' in sys.argv}))
