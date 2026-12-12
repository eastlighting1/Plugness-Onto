"""Complete independent scenario prerequisites without erasing their test trigger."""
import json,hashlib,subprocess,tempfile,re,sys,copy
from pathlib import Path
root=Path(__file__).resolve().parents[2];yaml=Path(sys.argv[1]).resolve();onto=Path(sys.argv[2]).resolve()
def call(exe,cwd,ir):
 req=[{'jsonrpc':'2.0','id':1,'method':'handshake','params':{'protocol':1,'irVersions':['plugness.dev/ir/v1alpha1'],'core':{'name':'plugness','version':'0.1.0'}}},{'jsonrpc':'2.0','id':2,'method':'export','params':{'ir':ir}}]
 p=subprocess.run([str(exe)],cwd=cwd,input=''.join(json.dumps(r)+'\n' for r in req),capture_output=True,text=True,encoding='utf-8',timeout=60);response=json.loads(p.stdout.splitlines()[1]);assert 'error' not in response,response;return response['result']
with tempfile.TemporaryDirectory(prefix='scenario-prerequisites-') as temp:
 for path in sorted((root/'conformance/scenarios').glob('*/expected.ir.json')):
  name=path.parent.name;manifest_path=path.parent/'scenario.json';manifest=json.loads(manifest_path.read_text());rs=json.loads(path.read_text());before=copy.deepcopy(rs)
  native=name in ['class-level-rules','ordering-priority']
  shield=any(r['kind']=='Shield' and r['name']=='shield-basic' for r in rs)
  for r in rs:
   if r['kind']=='Blueprint':
    if not shield:r['spec'].setdefault('shield',[])
    if 'Bash' in r['spec'].get('tools',[]) and name not in ['fence-vs-write']:
     r['spec'].setdefault('fence',{}).setdefault('shell','on')
    if 'orders.order_status' in r['spec'].get('tools',[]):r['spec'].setdefault('secrets',{})['orders']=['secret://orders-db']
  if name=='routes-intent':
   names={r['name'] for r in rs if r['kind']=='Blueprint'}
   for bp in ['coder','reviewer']:
    if bp not in names:rs.append({'kind':'Blueprint','name':bp,'spec':{'instructions':'Handle '+bp+' tasks.','tools':['Read'],'shield':[]}})
  if name=='shield-input-output':rs=[r for r in rs if not(r['kind']=='Shield' and r['name']=='shield-basic')]
  code={}
  for r in rs:
   if r['kind']=='Extension':
    content=b'// Deterministic fixture code; no network or credentials.\nprocess.stdin.resume();\n'
    digest=hashlib.sha256(json.dumps([['main.js',hashlib.sha256(content).hexdigest()]],separators=(',',':')).encode()).hexdigest()
    r['spec']['code_sha256']=digest;r['spec']['run']=['node','plugness_ext/'+r['name']+'/main.js'];code[r['name']]=content
  if rs==before:continue
  ir={'irVersion':'plugness.dev/ir/v1alpha1','frontend':{'name':'yaml','version':'0.1.0','binarySha256':'a'*64},'inputs':[{'path':'independent-fixture','sha256':'b'*64}],'resources':[dict(r,origin={'spec':{'layer':'project','source':'independent-fixture','line':1,'column':1}}) for r in rs]}
  plans={repo:call(exe,temp,ir) for repo,exe in [('plugness-iac',yaml),('plugness-onto',onto)] if not(native and repo=='plugness-onto')}
  for repo,plan in plans.items():
   dest=root/'conformance'/{'plugness-iac':'yaml','plugness-onto':'onto'}[repo]/'scenarios'/name
   for old in dest.rglob('*.yaml'):
    assert old.resolve().is_relative_to(dest.resolve());old.unlink()
   for f in plan['files']:
    target=dest/f['path'];target.parent.mkdir(parents=True,exist_ok=True);target.write_text(f['content'],encoding='utf-8',newline='\n')
  if native:
   dest=root/'conformance/onto/scenarios'/name;entry=dest/'plugness.onto.ttl';s=entry.read_text();s+='\nex:coder plg:shield <http://www.w3.org/1999/02/22-rdf-syntax-ns#nil> ; plg:fenceShell "on" .\n';entry.write_text(s,encoding='utf-8')
  for repo in ['plugness-iac','plugness-onto']:
   dest=root/'conformance'/{'plugness-iac':'yaml','plugness-onto':'onto'}[repo]/'scenarios'/name
   includes=[]
   for ext,content in code.items():
    directory=dest/'plugness_ext'/ext;directory.mkdir(parents=True,exist_ok=True);(directory/'main.js').write_bytes(content)
    declaration=directory/'extension.yaml'
    if declaration.exists():
     # Explicit inclusion keeps the declaration outside the hashed code tree;
     # otherwise a literal pin would recursively hash itself (IF-EXT-10).
     target=dest/'extension-declarations'/(ext+'.yaml');target.parent.mkdir(exist_ok=True);declaration.replace(target);includes.append('extension-declarations/'+ext+'.yaml')
   if includes:
    entry=dest/'plugness.yaml';s=entry.read_text();s=s.replace('spec:\n','spec:\n  include: '+json.dumps(includes)+'\n',1);entry.write_text(s,encoding='utf-8')
  path.write_text(json.dumps(rs,indent=2)+'\n',encoding='utf-8')
  for filename in ['expected.ir.json','expected.projected.json']:
   existing=root/'conformance/yaml/scenarios'/name/filename
   if existing.exists():existing.write_text(json.dumps(rs,indent=2)+'\n',encoding='utf-8')
  manifest.pop('expectedSnapshotId',None);manifest_path.write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8');print(name,'prerequisites repaired',flush=True)
