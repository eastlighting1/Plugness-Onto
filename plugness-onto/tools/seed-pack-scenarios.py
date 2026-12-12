"""Independent pack-table oracle: parse documents, overlay maps, never compile.

The six cases retain native use statements. Their expected specs come directly
from the shipped neutral contract documents and an intentionally small overlay.
"""
import copy,json,subprocess,sys,re
from pathlib import Path
root=Path(__file__).resolve().parents[2]
parser=root/'target/debug/examples/fixture-yaml-json.exe'
names=['starter','readonly','code-worker','reviewer','net-closed','shield-basic']
paths=sorted(p for n in names for p in (root/'plugness-iac/packs'/n/'1').glob('*.yaml'))
parsed=json.loads(subprocess.check_output([str(parser),*map(str,paths)],encoding='utf-8'))
packs={n:[] for n in names};deps={}
for row in parsed:
 n=Path(row['path']).parent.parent.name
 for d in row['documents']:
  if d['kind']=='PackMeta':deps[n]=[u.split('/')[-1].split('@')[0] for u in d.get('uses',[])]
  else:packs[n].append(d)
def merge(a,b):
 for k,v in b.items():
  if isinstance(v,dict) and isinstance(a.get(k),dict):merge(a[k],v)
  else:a[k]=copy.deepcopy(v)
def order(name):
 result=[]
 def visit(n):
  for dep in deps[n]:visit(dep)
  if n not in result:result.append(n)
 visit(name);return result
def doc(k,n,s):return {'apiVersion':'plugness/v1alpha1','kind':k,'metadata':{'name':n},'spec':s}
for name in names:
 scenario='pack-use-and-lock' if name=='starter' else 'pack-use-and-lock--'+name
 project={};bp={'instructions':'Perform the task.','tools':['Read']};standalone={}
 for n in dict.fromkeys(order('starter')+order(name)):
  for d in packs[n]:
   kind=d['kind'];ident=d['metadata']['name']
   if ident=='pack-defaults':
    # starter is selected on Project; the named second pack on Blueprint.
    if kind=='Project' and n=='starter':merge(project,d['spec'])
    elif kind=='Blueprint' and n in order(name):merge(bp,d['spec'])
   else:merge(standalone.setdefault((kind,ident),{}),d['spec'])
 project['default_domain']='default'
 expected=[{'kind':'Project','name':'demo','spec':project},{'kind':'Blueprint','name':'worker','spec':bp}]+[{'kind':k,'name':n,'spec':s} for (k,n),s in standalone.items()]
 yp=root/'conformance/yaml/scenarios'/scenario;yp.mkdir(parents=True,exist_ok=True)
 bp_native={'instructions':'Perform the task.'}
 if name=='starter':bp_native['tools']=['Read']
 else:bp_native['use']=['plugness:pack/'+name+'@1']
 if name in ('shield-basic','net-closed'):bp_native['tools']=['Read']
 (yp/'plugness.yaml').write_text(json.dumps(doc('Project','demo',{'use':['plugness:pack/starter@1']}),indent=2)+'\n---\n'+json.dumps(doc('Blueprint','worker',bp_native),indent=2)+'\n',encoding='utf-8')
 op=root/'conformance/onto/scenarios'/scenario;op.mkdir(parents=True,exist_ok=True)
 use='' if name=='starter' else ' ; plg:use ( <plugness:pack/'+name+'@1> )'
 uses=' ; plg:uses ex:Read' if name in ('starter','shield-basic','net-closed') else ''
 ttl='@prefix ex: <https://example.org/demo#> .\n@prefix plg: <https://plugness.dev/onto/core#> .\nex:demo a plg:Project ; plg:use ( <plugness:pack/starter@1> ) .\nex:worker a plg:Blueprint ; plg:instructions "Perform the task."'+uses+use+' .\nex:Read a plg:ReadTool ; plg:toolName "Read" .\n'
 (op/'plugness.onto.ttl').write_text(ttl,encoding='utf-8')
 out=root/'conformance/scenarios'/scenario;out.mkdir(parents=True,exist_ok=True)
 manifest={'id':'SC-'+scenario,'expect':'ir','frontends':['yaml','onto'],'kinds':sorted({r['kind'] for r in expected}),'components':['RBL'],'verifies':['FR-YML-09','FR-YML-10','FR-ONT-12','VT-PAR-10'],'milestone':'M3','compareLocation':False,'pack':name,'variants':[]}
 if name=='starter':manifest['variants']=['SC-pack-use-and-lock--'+n for n in names[1:]]
 else:manifest['parentScenario']='SC-pack-use-and-lock'
 (out/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8')
 (out/'expected.ir.json').write_text(json.dumps(expected,indent=2)+'\n',encoding='utf-8')
 (out/'intent.md').write_text('# '+manifest['id']+'\nNative pack/profile use; independent neutral-document expected IR. Dependency order: '+', '.join(order(name))+'.\n',encoding='utf-8')
 print(scenario)
