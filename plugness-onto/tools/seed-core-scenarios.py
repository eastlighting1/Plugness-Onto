"""Stage-4/6 scenarios use independently authored IR and real frontend sources."""
import json,subprocess,tempfile,sys,re,copy
from pathlib import Path
root=Path(__file__).resolve().parents[2];executables={'yaml':Path(sys.argv[1]).resolve(),'onto':Path(sys.argv[2]).resolve()}
base=[{'kind':'Project','name':'demo','spec':{'domains':[{'id':'main','paths':['.']}],'default_domain':'main','classes':{'standard':{'model':'m','max_turns':20}}}},{'kind':'Blueprint','name':'worker','spec':{'instructions':'Perform the task.','tools':['Read'],'shield':[]}}]
def spec(rs,kind):return next(r['spec'] for r in rs if r['kind']==kind)
def add(rs,kind,name,s):rs.append({'kind':kind,'name':name,'spec':s})
cases={}
def case(name,fn,codes,warning=False):
 rs=copy.deepcopy(base);fn(rs);cases[name]=(rs,codes,warning)
def policy(rs,rules):spec(rs,'Blueprint').update(tools=['Bash'],policy=['commands'],fence={'shell':'on'});add(rs,'Policy','commands',{'rules':rules})
case('shadowed-rule',lambda r:policy(r,[{'id':'r1','tool':'Bash','decide':'deny'},{'id':'r2','tool':'Bash','decide':'allow','match':{'argv':['ls']}}]),['PLG-6003'],True)
case('allow-all-argv',lambda r:policy(r,[{'id':'all','tool':'Bash','decide':'allow','match':{'argv':['**']}}]),['PLG-6004'],True)
case('plaintext-secret',lambda r:spec(r,'Blueprint').update(instructions='Synthetic fixture sentinel sk-TESTSCENARIO000000000000'),['PLG-6005'])
def sql(rs):
 add(rs,'Connector','db',{'type':'sql','driver':'sqlite','target':'secret://db','tools':[{'name':'free_input','description':'Unsafe argument name','query':'select 1','input':{'type':'object','properties':{'sql':{'type':'string'}}},'returns':['value']},{'name':'free_template','description':'Unsafe identifier interpolation','query':'select * from {{table}}','input':{'type':'object','properties':{'table':{'type':'string'}}},'returns':['value']}]})
 spec(rs,'Blueprint').update(tools=['db.free_input','db.free_template'],secrets={'db':['secret://db']})
case('free-sql-connector',sql,['PLG-6007','PLG-6007'])
case('requires-lowered',lambda r:(spec(r,'Project').update(requires={'egress':'L2'}),spec(r,'Blueprint').update(requires={'egress':'L1'})),['PLG-6008'])
case('unused-resource',lambda r:add(r,'Policy','orphan',{'rules':[]}),['PLG-6009'],True)
case('web-without-egress',lambda r:(spec(r,'Blueprint').update(web='on'),add(r,'Blueprint','network',{'instructions':'Network use.','tools':['Read'],'shield':[],'fence':{'net':'egress'}})),['PLG-6010','PLG-6010'])
case('err-missing-reference',lambda r:spec(r,'Blueprint').update(policy=['nope']),['PLG-4001'])
case('err-domain-undeclared',lambda r:spec(r,'Blueprint').update(domains=['billing']),['PLG-4004'])
case('domain-overlap',lambda r:spec(r,'Project').update(domains=[{'id':'a','paths':['apps']},{'id':'b','paths':['apps/web']}],default_domain='a'),['PLG-6011'])
case('lease-too-short',lambda r:add(r,'Operations','ops',{'dispatch':{'lease':'2m','heartbeat':'1m'}}),['PLG-6019'])
case('cache-not-readonly',lambda r:(add(r,'Cache','reviews',{'task_types':['review']}),spec(r,'Blueprint').update(cache='reviews',tools=['Read','Write'])),['PLG-6020'])
text=(root/'docs/design/SRS-Annexes/F-verification-specification.md').read_text(encoding='utf-8')
with tempfile.TemporaryDirectory() as temp:
 for name,(rs,codes,warning) in cases.items():
  ir={'irVersion':'plugness.dev/ir/v1alpha1','frontend':{'name':'yaml','version':'0.1.0','binarySha256':'a'*64},'inputs':[{'path':'independent-fixture','sha256':'b'*64}],'resources':[dict(r,origin={'spec':{'layer':'project','source':'independent-fixture','line':1,'column':1}}) for r in rs]}
  plans={}
  try:
   for frontend,exe in executables.items():
    req=[{'jsonrpc':'2.0','id':1,'method':'handshake','params':{'protocol':1,'irVersions':['plugness.dev/ir/v1alpha1'],'core':{'name':'plugness','version':'0.1.0'}}},{'jsonrpc':'2.0','id':2,'method':'export','params':{'ir':ir}}]
    p=subprocess.run([str(exe)],cwd=temp,input=''.join(json.dumps(r)+'\n' for r in req),capture_output=True,text=True,encoding='utf-8',timeout=60);reply=json.loads(p.stdout.splitlines()[1]);assert 'error' not in reply,reply;plans[frontend]=reply['result']
  except Exception as error:print(name,'FAILED',error,flush=True);continue
  for frontend,plan in plans.items():
   repo='plugness-iac' if frontend=='yaml' else 'plugness-onto'
   for f in plan['files']:
    path=root/'conformance'/{'plugness-iac':'yaml','plugness-onto':'onto'}[repo]/'scenarios'/name/f['path'];path.parent.mkdir(parents=True,exist_ok=True);path.write_text(f['content'],encoding='utf-8',newline='\n')
  block=text.split('**SC-'+name+'**')[1].split('**SC-')[0];target=root/'conformance/scenarios'/name;target.mkdir(parents=True,exist_ok=True)
  manifest={'id':'SC-'+name,'expect':'ir+diagnostics' if warning else 'diagnostics','phase':'core','frontends':['yaml','onto'],'kinds':sorted({r['kind'] for r in rs}),'components':sorted(set(re.findall(r'\b[A-Z]{3}\b',block.split('- *Input.*')[0]))),'verifies':sorted(set(re.findall(r'(?:FR|DR|RS|IR)-[A-Z0-9-]+',block))),'milestone':'M7','compareLocation':False,'variants':[]}
  if name=='plaintext-secret':manifest['sentinel']='sk-TESTSCENARIO000000000000';manifest['reason']='SecretRef scalar constraints reject a plaintext auth.secret before stage 6; a synthetic instruction sentinel independently reaches the stage-6 whole-configuration secret scanner.'
  (target/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8');(target/'expected.ir.json').write_text(json.dumps(rs,indent=2)+'\n',encoding='utf-8');(target/'expected.diagnostics.json').write_text(json.dumps([{'code':c,'severity':'warning' if warning else 'error'} for c in sorted(codes)],indent=2)+'\n',encoding='utf-8');(target/'intent.md').write_text('# SC-'+name+'\n'+block,encoding='utf-8');print(name,'authored',flush=True)
