"""Concrete shipped-pack layers, run overrides, and independently pinned origins."""
import copy,json,shutil
from pathlib import Path
root=Path(__file__).resolve().parents[2];central=root/'conformance/scenarios'
base=json.loads((central/'pack-use-and-lock--code-worker/expected.ir.json').read_text(encoding='utf-8'))
readonly=json.loads((central/'pack-use-and-lock--readonly/expected.ir.json').read_text(encoding='utf-8'))
base += [r for r in readonly if r['kind']=='Policy']
def doc(k,n,s):return json.dumps({'apiVersion':'plugness/v1alpha1','kind':k,'metadata':{'name':n},'spec':s},indent=2)+'\n'
for run in [True,False]:
 name='merge-order' if run else 'merge-order--without-run';expected=copy.deepcopy(base)
 next(r['spec'] for r in expected if r['kind']=='Project')['classes']['standard']['max_turns']=60
 bp=next(r for r in expected if r['kind']=='Blueprint');bp['name']='coder';bp['spec']['class']='deep' if run else 'fast'
 path=root/'conformance/yaml/scenarios'/name;(path/'.plugness/blueprints').mkdir(parents=True,exist_ok=True)
 (path/'plugness.yaml').write_text(doc('Project','demo',{'use':['plugness:pack/starter@1'],'classes':{'standard':{'max_turns':60}}}),encoding='utf-8')
 (path/'.plugness/blueprints/coder.yaml').write_text(doc('Blueprint','coder',{'use':['plugness:pack/readonly@1','plugness:pack/code-worker@1'],'class':'fast','instructions':'Perform the task.'}),encoding='utf-8')
 origins=[{'kind':'Blueprint','name':'coder','path':'spec.class','layer':'run' if run else 'blueprint'},{'kind':'Blueprint','name':'coder','path':'spec.instructions','layer':'blueprint','source':'.plugness/blueprints/coder.yaml'},{'kind':'Blueprint','name':'coder','path':'spec.fence.fs','layer':'pack','source':'plugness:pack/code-worker@1'},{'kind':'Project','name':'demo','path':'spec.classes.standard.max_turns','layer':'project','source':'plugness.yaml'},{'kind':'Project','name':'demo','path':'spec.classes.standard.model','layer':'pack','source':'plugness:pack/starter@1'}]
 manifest={'id':'SC-'+name,'expect':'ir','frontends':['yaml'],'reason':'YAML authoring layer precedence and source provenance have no literal ontology layer counterpart; other paired scenarios cover all resulting resource meanings.','kinds':sorted({r['kind'] for r in expected}),'components':['RBL'],'verifies':['FR-YML-08','FR-YML-16','DR-RBL-18','DR-RBL-19'],'milestone':'M3','variants':['SC-merge-order--without-run'] if run else [],'args':{'set':['Blueprint/coder:spec.class=deep']} if run else {}}
 if not run:manifest['parentScenario']='SC-merge-order'
 out=central/name;out.mkdir(parents=True,exist_ok=True)
 for file,value in [('scenario.json',manifest),('expected.ir.json',expected),('expected.origin.json',origins)]:
  (out/file).write_text(json.dumps(value,indent=2)+'\n',encoding='utf-8')
 (out/'intent.md').write_text('# SC-'+name+'\nThe shipped packs have no class override and Project has no class scalar. This concrete fixture exercises their actual ordered fence/tools overrides, Project nested class-map override, Blueprint class, and run class override. It asserts five winning origins; IR intentionally does not contain fictitious history for overwritten values.\n',encoding='utf-8')
