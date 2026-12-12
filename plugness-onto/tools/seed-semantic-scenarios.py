"""Author independent Annex F resource fixtures, then render frontend sources.

Expected specifications are constructed below, never copied from compilation.
The parity job separately compiles both rendered languages against those oracles.
"""
import copy,json,re,subprocess,tempfile,sys
from pathlib import Path
root=Path(__file__).resolve().parents[2]
yaml=Path(sys.argv[1]).resolve();onto=Path(sys.argv[2]).resolve()
baseline=json.loads((root/'conformance/yaml/scenarios/minimal-project/expected.projected.json').read_text(encoding='utf-8'))
text=(root/'docs/design/SRS-Annexes/F-verification-specification.md').read_text(encoding='utf-8')
def call(exe,cwd,method,params):
    requests=[{'jsonrpc':'2.0','id':1,'method':'handshake','params':{'protocol':1,'irVersions':['plugness.dev/ir/v1alpha1'],'core':{'name':'plugness','version':'0.1.0'}}},{'jsonrpc':'2.0','id':2,'method':method,'params':params}]
    p=subprocess.run([str(exe)],cwd=cwd,input=''.join(json.dumps(r)+'\n' for r in requests),text=True,capture_output=True,encoding='utf-8',timeout=60)
    assert p.returncode==0,p.stderr
    result=json.loads(p.stdout.splitlines()[1]);assert 'error' not in result,result
    return result['result']
def resources():return copy.deepcopy(baseline)
def spec(rs,kind,name=None):return next(r['spec'] for r in rs if r['kind']==kind and (name is None or r['name']==name))
def add(rs,kind,name,s):rs.append({'kind':kind,'name':name,'spec':s})
cases={}
def case(name,fn):
    rs=resources();fn(rs);cases[name]=rs
case('multi-domain-monorepo',lambda r:(spec(r,'Project').update(domains=[{'id':'web','paths':['apps/web']},{'id':'api','paths':['apps/api']}],default_domain='api'),spec(r,'Blueprint').update(domains=['api'])))
case('workcell-config',lambda r:spec(r,'Project').update(workcell={'mode':'copy'}))
case('class-presets',lambda r:(spec(r,'Project').update(classes={'fast':{'model':'m-small','max_turns':10},'standard':{'model':'m-mid','max_turns':30},'deep':{'model':'m-large','effort':'high','max_turns':60}}),spec(r,'Project')['limits'].update(max_turns=100)))
case('brief-template',lambda r:(add(r,'Brief','task-template',{'template':'Goal: {{goal}}\n{{#if hint}}Hint: {{hint}}{{/if}}\n','optional':['hint']}),add(r,'Brief','task-1',{'from':'task-template','values':{'goal':'review','task_id':'task-1','base_commit':'a'*40,'done_criteria':['checked'],'hint':'be precise'}})))
def sql(r):
    add(r,'Connector','orders',{'type':'sql','driver':'sqlite','target':'secret://orders-db','tools':[{'name':'order_status','description':'Read order state','query':'select status, eta from orders where id = :id','input':{'type':'object','properties':{'id':{'type':'integer'}},'required':['id']},'returns':['status','eta'],'max_rows':10,'max_bytes':65536}]})
    spec(r,'Blueprint').update(tools=['Read','orders.order_status'])
case('connector-sql-readonly',sql)
case('tool-port-explicit',lambda r:(sql(r),spec(r,'Blueprint').update(tools=['Read','Bash','orders.order_status']),spec(r,'Project')['limits'].update(tools=['Read','Bash','orders.order_status'])))
case('policy-path-url-arg',lambda r:(add(r,'Policy','path-url-arg',{'rules':[{'id':'path','tool':'Read','match':{'path':{'within':'./docs'}},'decide':'allow'},{'id':'url','tool':'WebFetch','match':{'url':{'host':{'equals':'docs.example.com'}}},'decide':'allow'},{'id':'arg','tool':'Read','match':{'arg':{'pointer':'/limit','equals':10}},'decide':'ask'}]}),spec(r,'Blueprint').update(policy=['path-url-arg'])))
def deny_rules(r):
    spec(r,'Project')['limits']['deny_rules']=[{'id':'operator-'+cmd,'tool':'Bash','match':{'argv':['plugness',cmd,'**']},'decide':'deny'} for cmd in ['approve','deny','live','control','apply','serve']]+[{'id':'operator-task-accept','tool':'Bash','match':{'argv':['plugness','task','accept','**']},'decide':'deny'}]
    add(r,'Policy','try-allow',{'rules':[{'id':'try-approve','tool':'Bash','match':{'argv':['plugness','approve','**']},'decide':'allow'}]});spec(r,'Blueprint').update(policy=['try-allow'])
case('limits-deny-rules',deny_rules)
case('policy-extension',lambda r:(add(r,'Extension','path-guard',{'type':'rule','run':['node','ext.js'],'timeout':'2s','protocol':1,'code_sha256':'a'*64}),add(r,'Policy','guarded',{'rules':[],'extensions':['path-guard']}),spec(r,'Blueprint').update(policy=['guarded'])))
case('connector-secrets',lambda r:(add(r,'Connector','crm',{'type':'http','base_url':'https://crm.example.com','auth':{'scheme':'bearer','secret':'secret://crm-token'},'tools':[{'name':'get','description':'Read CRM','method':'GET','path':'/contact','input':{'type':'object'},'returns':['id']}]}),spec(r,'Blueprint').update(tools=['Read','crm.get'],secrets={'crm':['secret://crm-token']})))
case('routes-hub',lambda r:(add(r,'Blueprint','reviewer',{'instructions':'Review.','tools':['Read'],'handle':'reviewer@main'}),spec(r,'Blueprint','worker').update(handle='coder@main'),add(r,'Routes','hub',{'hub':{'routes':[{'id':'r1','from':'coder@main','to':'reviewer@main','types':['submit','question']}],'queue_limit':100,'max_payload_bytes':32768}})))
case('operations-dispatch-scale',lambda r:add(r,'Operations','ops',{'dispatch':{'max_concurrent':4,'lease':'10m','heartbeat':'1m','policies':[{'id':'nightly','blueprint':'worker','min_queue':3}]},'scale':{'max':4,'k':2,'interval':'30s','idle_timeout':'10m','retries':{'max':3,'backoff_base':'5s','backoff_cap':'5m','jitter_permille':100}}}))
case('knowledge-fts',lambda r:(add(r,'Knowledge','docs',{'sources':[{'id':'s1','paths':['docs/**/*.md'],'exclude':['docs/drafts/**']}],'chunking':{'strategy':'headings','max_lines':40,'overlap_lines':5},'search':{'mode':'keyword','top_k':5,'min_score':100}}),spec(r,'Blueprint').update(knowledge='docs')))
case('cache-readonly',lambda r:(add(r,'Cache','reviews',{'task_types':['review'],'ttl':'1h','max_entries':1000}),spec(r,'Blueprint').update(cache='reviews',fence={'fs':'read_only','net':'off','shell':'off'})))
case('watch-metrics',lambda r:add(r,'Watch','main',{'alarms':[{'id':'a1','metric':'decision_latency_ms','op':'gt','threshold':1000,'window':'5m'}]}))
case('shared-workspace',lambda r:(spec(r,'Blueprint').update(shared={'path':'shared','notes':'notes.md'}),add(r,'Blueprint','reviewer',{'instructions':'Review.','tools':['Read'],'shared':{'path':'shared','notes':'notes.md'}})))
case('backends-and-retention',lambda r:spec(r,'Project').update(backends={'notifier':{'options':{'channel':'file'}}},retention={'trail':'365d','ledger':'365d','sessions':'14d','payload':'hash_only'},hooks={'timeout':'2s','observe_fail_open':False}))
case('control-approvals',lambda r:spec(r,'Project').update(control={'allow':['stop','pause','resume'],'issuers':['operator','main_agent']},approvals={'timeout':'10m','notify':'file','notify_target':'.plugness/approvals.log'}))
def extensions(r):
    for kind in ['rule','connector','check','scanner','classifier','backend']:add(r,'Extension','ext-'+kind,{'type':kind,'run':['node','ext.js'],'timeout':'2s','protocol':1,'code_sha256':'a'*64})
    spec(r,'Project').update(backends={'index':{'extension':'ext-backend'}})
case('extension-backend',extensions)
case('shield-input-output',lambda r:(add(r,'Shield','strict',{'input':{'patterns':[{'id':'deny-injection','regex':'ignore previous instructions','action':'block'}]},'output':{'pii':{'patterns':[{'id':'ssn','regex':'[0-9]{3}-[0-9]{2}-[0-9]{4}','label':'ssn'}]}}}),spec(r,'Blueprint').update(shield=['strict'])))
def all_kinds(r):
    sql(r)
    add(r,'Policy','read',{'rules':[{'id':'read','tool':'Read','decide':'allow'}],'extensions':['path-guard']})
    add(r,'Brief','task-template',{'template':'Task {{task_id}}: {{goal}}'})
    add(r,'Check','result',{'schema':{'type':'object'}})
    add(r,'Egress','closed',{'allow':[],'ports':[]})
    add(r,'Routes','main',{'intent':{'task_types':{'review':'worker'}}})
    add(r,'Budget','limited',{'limits':{'session_usd':'2'},'pricing':{'version':'p1','models':{m:{'input_per_mtok':'1','output_per_mtok':'2'} for m in ['haiku','sonnet','opus']}}})
    add(r,'Operations','ops',{'dispatch':{'max_concurrent':2}})
    add(r,'Knowledge','docs',{'sources':[{'id':'docs','paths':['docs/**/*.md']}]})
    add(r,'Cache','reviews',{'task_types':['review'],'ttl':'1h'})
    add(r,'Watch','main',{'export':{'otlp':{'enabled':False}}})
    add(r,'Extension','path-guard',{'type':'rule','run':['node','ext.js'],'timeout':'2s','protocol':1,'code_sha256':'a'*64})
    spec(r,'Blueprint').update(policy=['read'],check='result',egress='closed',budget='limited',knowledge='docs',cache='reviews',fence={'fs':'read_only','net':'off','shell':'off'})
case('all-kinds',all_kinds)

with tempfile.TemporaryDirectory(prefix='plugness-scenario-author-') as temp:
  for name,rs in cases.items():
    target=root/'conformance/scenarios'/name;target.mkdir(parents=True,exist_ok=True)
    if (target/'scenario.json').exists():continue
    block=text.split('**SC-'+name+'**',1)[1].split('**SC-',1)[0]
    ir={'irVersion':'plugness.dev/ir/v1alpha1','frontend':{'name':'yaml','version':'0.1.0','binarySha256':'a'*64},'inputs':[{'path':'independent-fixture','sha256':'b'*64}],'resources':[dict(r,origin={'spec':{'layer':'project','source':'independent-fixture','line':1,'column':1}}) for r in rs]}
    plans={}
    try:
      for frontend,exe,repo in [('yaml',yaml,'plugness-iac'),('onto',onto,'plugness-onto')]:plans[repo]=call(exe,temp,'export',{'ir':ir})
    except Exception as e:print(name,'FAILED',e,flush=True);continue
    for repo,plan in plans.items():
      for f in plan['files']:
        path=root/'conformance'/{'plugness-iac':'yaml','plugness-onto':'onto'}[repo]/'scenarios'/name/f['path'];path.parent.mkdir(parents=True,exist_ok=True);path.write_text(f['content'],encoding='utf-8',newline='\n')
    manifest={'id':'SC-'+name,'expect':'ir','frontends':['yaml','onto'],'kinds':sorted({r['kind'] for r in rs}),'components':sorted(set(re.findall(r'\b[A-Z]{3}\b',block.split('- *Input.*')[0]))),'verifies':sorted(set(re.findall(r'(?:FR|DR|RS|IR)-[A-Z0-9-]+',block))),'milestone':'M7','compareLocation':False,'variants':[]}
    (target/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8')
    (target/'expected.ir.json').write_text(json.dumps(rs,indent=2)+'\n',encoding='utf-8')
    (target/'intent.md').write_text('# SC-'+name+'\n'+block.split('####')[0],encoding='utf-8')
    print(name,'authored',flush=True)
