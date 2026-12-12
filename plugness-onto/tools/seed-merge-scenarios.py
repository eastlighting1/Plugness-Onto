"""Native list replacement/append/prepend; independent expanded pack oracle."""
import json,copy,subprocess,tempfile,sys
from pathlib import Path
root=Path(__file__).resolve().parents[2];onto=Path(sys.argv[1]).resolve()
base=json.loads((root/'conformance/scenarios/pack-use-and-lock--readonly/expected.ir.json').read_text(encoding='utf-8'))
expected=[r for r in base if r['kind']!='Blueprint'];bp=next(r['spec'] for r in base if r['kind']=='Blueprint')
documents=[{'apiVersion':'plugness/v1alpha1','kind':'Project','metadata':{'name':'demo'},'spec':{'use':['plugness:pack/starter@1']}}]
for name,tools,operation in [('a',['Grep'],['Grep']),('b',['Read','Write'],{'$append':['Write']}),('c',['Glob','Read'],{'$prepend':['Glob']})]:
 s=copy.deepcopy(bp);s['tools']=tools
 native={'use':['plugness:pack/readonly@1'],'instructions':'Perform the task.','tools':operation}
 if name=='b':s['fence']['fs']='workcell';native['fence']={'fs':'workcell'}
 expected.append({'kind':'Blueprint','name':name,'spec':s});documents.append({'apiVersion':'plugness/v1alpha1','kind':'Blueprint','metadata':{'name':name},'spec':native})
name='merge-append-prepend';yp=root/'conformance/yaml/scenarios'/name;yp.mkdir(parents=True,exist_ok=True);(yp/'plugness.yaml').write_text('\n---\n'.join(json.dumps(d,indent=2) for d in documents)+'\n',encoding='utf-8')
ir={'irVersion':'plugness.dev/ir/v1alpha1','frontend':{'name':'yaml','version':'0.1.0','binarySha256':'a'*64},'inputs':[{'path':'independent-fixture','sha256':'b'*64}],'resources':[dict(r,origin={'spec':{'layer':'project','source':'independent-fixture','line':1,'column':1}}) for r in expected]}
requests=[{'jsonrpc':'2.0','id':1,'method':'handshake','params':{'protocol':1,'irVersions':['plugness.dev/ir/v1alpha1'],'core':{'name':'plugness','version':'0.1.0'}}},{'jsonrpc':'2.0','id':2,'method':'export','params':{'ir':ir}}]
with tempfile.TemporaryDirectory() as tmp:
 p=subprocess.run([str(onto)],cwd=tmp,input=''.join(json.dumps(r)+'\n' for r in requests),capture_output=True,text=True,encoding='utf-8',timeout=60);reply=json.loads(p.stdout.splitlines()[1]);assert 'error' not in reply,reply
 for f in reply['result']['files']:
  path=root/'conformance/onto/scenarios'/name/f['path'];path.parent.mkdir(parents=True,exist_ok=True);path.write_text(f['content'],encoding='utf-8')
out=root/'conformance/scenarios'/name;out.mkdir(parents=True,exist_ok=True)
manifest={'id':'SC-'+name,'expect':'ir','frontends':['yaml','onto'],'authoringFrontends':['yaml'],'reason':'YAML merge operators are authoring syntax; the ontology fixture states the independently expected resulting sets.','kinds':sorted({r['kind'] for r in expected}),'components':['RBL'],'verifies':['FR-YML-08','DR-RBL-18'],'milestone':'M3','variants':[]}
(out/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8');(out/'expected.ir.json').write_text(json.dumps(expected,indent=2)+'\n',encoding='utf-8');(out/'intent.md').write_text('# SC-'+name+'\nThree blueprints exercise replacement, append and prepend with actual readonly pack. B explicitly chooses workcell fence so its intentional Write capability is semantically valid.\n',encoding='utf-8')
