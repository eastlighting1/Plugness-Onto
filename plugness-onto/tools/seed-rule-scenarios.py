"""Seven native rule phases with independently written expanded resource specs."""
import copy,json,subprocess,tempfile,sys
from pathlib import Path
root=Path(__file__).resolve().parents[2];onto=Path(sys.argv[1]).resolve()
project={'domains':[{'id':'main','paths':['.']}],'default_domain':'main','classes':{'standard':{'model':'m','max_turns':20}}}
def r(kind,name,spec):return {'kind':kind,'name':name,'spec':spec}
def rule(id,when,apply):return {'id':id,'target':{'blueprint':'worker'},'when':when,'apply':apply}
patterns=[{'id':'secret','regex':'fixture-secret','action':'block'}]
pii=[{'id':'key','regex':'fixture-key','label':'key'}]
alarm={'id':'slow','metric':'decision_latency_ms','op':'gt','threshold':100,'window':'1m'}
rules=[rule('tools','before_assignment',{'tools':{'references':['Read']}}),rule('budget','before_turn',{'budget':{'reference':'small'}}),rule('input','on_input',{'shield':{'input':{'patterns':patterns}}}),rule('policy','before_tool',{'policy':{'rules':[{'id':'read','tool':'Read','decide':'allow'}]}}),rule('output','after_tool',{'shield':{'output':{'pii':{'patterns':pii}}}}),rule('complete','on_complete',{'output':{'required_fields':['ok']}}),rule('watch','on_period',{'watch':{'alarms':[alarm]}})]
initial=[r('Project','demo',dict(project,rules=rules)),r('Blueprint','worker',{'instructions':'Perform the task.','shield':[]}),r('Budget','small',{'limits':{'task_usd':'10'},'pricing':{'version':'fixture-v1','models':{'m':{'input_per_mtok':'1','output_per_mtok':'2'}}}}),r('Watch','watch',{})]
expected=[r('Project','demo',project),r('Blueprint','worker',{'instructions':'Perform the task.','tools':['Read'],'shield':['worker-rules'],'budget':'small','policy':['worker-rules-allow'],'check':'worker-output'}),r('Budget','small',{'limits':{'task_usd':'10'},'pricing':{'version':'fixture-v1','models':{'m':{'input_per_mtok':'1','output_per_mtok':'2'}}}}),r('Watch','watch',{'alarms':[dict(alarm,blueprint='worker')]}),r('Shield','worker-rules',{'input':{'patterns':patterns},'output':{'pii':{'patterns':pii}}}),r('Policy','worker-rules-allow',{'rules':[{'id':'read','tool':'Read','decide':'allow'}]}),r('Check','worker-output',{'schema':{'type':'object','required':['ok']}})]
cases={'rules-shorthand':(initial,expected)}
warn=rule('isolate','before_tool',{'guardrails':{'network':'off','enforcement':'L3'}});warn['on_unavailable']='warn'
cases['rules-on-unavailable']=([r('Project','demo',dict(project,rules=[warn])),r('Blueprint','worker',{'instructions':'Perform the task.','tools':['Read'],'shield':[]})],[r('Project','demo',project),r('Blueprint','worker',{'instructions':'Perform the task.','tools':['Read'],'shield':[],'fence':{'net':'off'},'requires':{'egress':'L3'},'on_unavailable':'warn'})])
with tempfile.TemporaryDirectory() as tmp:
 for name,(initial,expected) in cases.items():
  y=root/'conformance/yaml/scenarios'/name;y.mkdir(parents=True,exist_ok=True)
  docs=[{'apiVersion':'plugness/v1alpha1','kind':d['kind'],'metadata':{'name':d['name']},'spec':d['spec']} for d in initial]
  (y/'plugness.yaml').write_text('\n---\n'.join(json.dumps(d,indent=2) for d in docs)+'\n',encoding='utf-8')
  ir={'irVersion':'plugness.dev/ir/v1alpha1','frontend':{'name':'yaml','version':'0.1.0','binarySha256':'a'*64},'inputs':[{'path':'independent-fixture','sha256':'b'*64}],'resources':[dict(d,origin={'spec':{'layer':'project','source':'independent-fixture','line':1,'column':1}}) for d in expected]}
  (root/'target/rules-fixture-debug.json').write_text(json.dumps(ir),encoding='utf-8')
  requests=[{'jsonrpc':'2.0','id':1,'method':'handshake','params':{'protocol':1,'irVersions':['plugness.dev/ir/v1alpha1'],'core':{'name':'plugness','version':'0.1.0'}}},{'jsonrpc':'2.0','id':2,'method':'export','params':{'ir':ir}}]
  p=subprocess.run([str(onto)],cwd=tmp,input=''.join(json.dumps(r)+'\n' for r in requests),capture_output=True,text=True,encoding='utf-8',timeout=60);reply=json.loads(p.stdout.splitlines()[1]);assert 'error' not in reply,reply
  for f in reply['result']['files']:
   path=root/'conformance/onto/scenarios'/name/f['path'];path.parent.mkdir(parents=True,exist_ok=True);path.write_text(f['content'],encoding='utf-8')
  out=root/'conformance/scenarios'/name;out.mkdir(parents=True,exist_ok=True)
  manifest={'id':'SC-'+name,'expect':'ir','frontends':['yaml','onto'],'authoringFrontends':['yaml'],'reason':'YAML rules have no ontology shorthand; the ontology source explicitly expresses the independently specified expanded resources.','kinds':sorted({d['kind'] for d in expected}),'components':['RBL','POL','OCK','BPT'],'verifies':['FR-YML-12','DR-RBL-04'],'milestone':'M3','variants':[]}
  (out/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8');(out/'expected.ir.json').write_text(json.dumps(expected,indent=2)+'\n',encoding='utf-8');(out/'intent.md').write_text('# '+manifest['id']+'\nSeven phases are native YAML; explicit ontology verifies the meaning independently. Core Reader supplies omitted on_unavailable default.\n',encoding='utf-8');print(name)
