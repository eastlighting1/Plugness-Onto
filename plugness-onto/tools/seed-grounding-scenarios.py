"""Independent explicit rule-order oracle and native class-rule source pairs."""
import json,subprocess,sys,tempfile,re
from pathlib import Path
root=Path(__file__).resolve().parents[2];yaml=Path(sys.argv[1]).resolve()
base=[{'kind':'Project','name':'demo','spec':{'domains':[{'id':'main','paths':['.']}],'default_domain':'main','classes':{'standard':{'model':'m','max_turns':20}}}},{'kind':'Blueprint','name':'coder','spec':{'instructions':'Review tool access.','tools':['Bash','Read','SendEmail'],'policy':['coder-policy'],'shield':[],'fence':{'shell':'on'}}}]
prefix='@prefix ex: <https://example.org/demo#> .\n@prefix plg: <https://plugness.dev/onto/core#> .\n@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n'
source=prefix+'''ex:demo a plg:Project ; plg:hasDomain ex:main ; plg:defaultDomain ex:main ; plg:hasClass ex:standard .
ex:main a plg:Domain ; plg:domainPath "." .
ex:standard a plg:Class ; plg:model "m" ; plg:maxTurns 20 .
ex:coder a plg:Blueprint ; plg:instructions "Review tool access." ; plg:uses ex:Bash, ex:Read, ex:SendEmail .
ex:Bash a plg:ShellTool ; plg:toolName "Bash" .
ex:Read a plg:ReadTool ; plg:toolName "Read" .
ex:SendEmail a plg:SecretBearingTool ; plg:toolName "SendEmail" .
ex:coder plg:shield <http://www.w3.org/1999/02/22-rdf-syntax-ns#nil> ; plg:fenceShell "on" .
'''
cases={'class-level-rules':([{'id':'no-secret-tools_sendemail','tool':'SendEmail','decide':'deny'}],source+'ex:no-secret-tools a plg:Rule ; plg:appliesTo plg:SecretBearingTool ; plg:decide plg:Deny .\n')}
# Every ordering key has a competing pair. Different argv conditions prevent
# equivalent-rule coalescing from hiding a wrong sort implementation.
specs=[('z-priority',-1,'allow','Tool'),('a-deny',0,'deny','Tool'),('b-ask',0,'ask','Tool'),('c-allow',0,'allow','Tool'),('d-individual',0,'deny','SendEmail'),('e-subclass',0,'deny','SecretBearingTool'),('f-iri',0,'deny','SendEmail'),('g-late',1,'deny','Tool')]
grounded=[];lines=[]
for name,priority,decision,target in specs:
    individual=target=='SendEmail';tools=['SendEmail'] if target in ('SendEmail','SecretBearingTool') else ['Bash','Read','SendEmail'];specificity=10000 if individual else 1 if target=='SecretBearingTool' else 0
    for tool in tools:grounded.append(((priority,{'deny':0,'ask':1,'allow':2}[decision],-specificity,'https://example.org/demo#'+name,tool),{'id':name if individual else name+'_'+tool.lower(),'tool':tool,'decide':decision,'match':{'arg':{'pointer':'/kind','equals':name}}}))
    lines.append(f'ex:{name} a plg:Rule ; plg:appliesTo {"ex:" if individual else "plg:"}{target} ; plg:decide plg:{decision.title()} ; plg:priority {priority} ; plg:match [ plg:arg [ plg:pointer "/kind" ; plg:equals "{name}" ] ] .\n')
cases['ordering-priority']=([r for _,r in sorted(grounded)],source+''.join(reversed(lines)))
baseline=(root/'docs/design/SRS-Annexes/F-verification-specification.md').read_text(encoding='utf-8')
with tempfile.TemporaryDirectory() as temp:
  for name,(rules,ttl) in cases.items():
    rs=base+[{'kind':'Policy','name':'coder-policy','spec':{'rules':rules}}]
    ir={'irVersion':'plugness.dev/ir/v1alpha1','frontend':{'name':'yaml','version':'0.1.0','binarySha256':'a'*64},'inputs':[{'path':'independent-fixture','sha256':'b'*64}],'resources':[dict(r,origin={'spec':{'layer':'project','source':'independent-fixture','line':1,'column':1}}) for r in rs]}
    req=[{'jsonrpc':'2.0','id':1,'method':'handshake','params':{'protocol':1,'irVersions':['plugness.dev/ir/v1alpha1'],'core':{'name':'plugness','version':'0.1.0'}}},{'jsonrpc':'2.0','id':2,'method':'export','params':{'ir':ir}}]
    output=subprocess.run([str(yaml)],cwd=temp,input=''.join(json.dumps(r)+'\n' for r in req),capture_output=True,text=True,encoding='utf-8',timeout=60);reply=json.loads(output.stdout.splitlines()[1]);assert 'error' not in reply,reply
    for f in reply['result']['files']:
      path=root/'conformance/yaml/scenarios'/name/f['path'];path.parent.mkdir(parents=True,exist_ok=True);path.write_text(f['content'],encoding='utf-8',newline='\n')
    opath=root/'conformance/onto/scenarios'/name/'plugness.onto.ttl';opath.parent.mkdir(parents=True,exist_ok=True);opath.write_text(ttl,encoding='utf-8',newline='\n')
    target=root/'conformance/scenarios'/name;target.mkdir(parents=True,exist_ok=True)
    manifest={'id':'SC-'+name,'expect':'ir','frontends':['yaml','onto'],'kinds':['Project','Blueprint','Policy'],'components':['POL'],'verifies':['FR-ONT-09','FR-ONT-10','VT-PAR-05','VT-PAR-08'],'milestone':'M6','compareLocation':False,'variants':[]}
    (target/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8');(target/'expected.ir.json').write_text(json.dumps(rs,indent=2)+'\n',encoding='utf-8')
    block=baseline.split('**SC-'+name+'**')[1].split('**SC-')[0];(target/'intent.md').write_text('# SC-'+name+'\n'+block,encoding='utf-8');print(name,'authored')
