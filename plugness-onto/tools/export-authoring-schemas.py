"""Refresh versioned authoring schemas from the supplied real FEP binaries.

Schema drift is checked separately by the parity workflow. This generator does
not bless scenario IR or runtime expectations and is never invoked by tests.
"""
import argparse,json,subprocess
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--yaml',required=True,type=Path);p.add_argument('--onto',required=True,type=Path);a=p.parse_args();root=Path(__file__).resolve().parents[2]
for label,exe,repo in [('yaml',a.yaml,'plugness-iac'),('onto',a.onto,'plugness-onto')]:
 requests=[{'jsonrpc':'2.0','id':1,'method':'handshake','params':{'protocol':1,'irVersions':['plugness.dev/ir/v1alpha1'],'core':{'name':'plugness','version':'0.1.0'}}},{'jsonrpc':'2.0','id':2,'method':'schema','params':{}}]
 result=subprocess.run([str(exe.resolve(strict=True))],input=''.join(json.dumps(v)+'\n' for v in requests),capture_output=True,text=True,encoding='utf-8',timeout=60,check=True)
 reply=json.loads(result.stdout.splitlines()[1]);assert 'error' not in reply,reply
 destination=root/'spec'/label;destination.mkdir(exist_ok=True)
 for row in reply['result']['schemas']:
  name=row['file'];assert Path(name).name==name and name.endswith('.json')
  path=destination/name;content=json.dumps(row['schema'],ensure_ascii=False,indent=2,sort_keys=True)+'\n'
  changed=not path.exists() or json.loads(path.read_text(encoding='utf-8'))!=row['schema']
  if changed:path.write_text(content,encoding='utf-8');print(label,name,'updated')
