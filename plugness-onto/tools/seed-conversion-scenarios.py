"""Give conversion workflows their full source matrix, preserving native syntax.

The parity runner executes deterministic export, recompiles and compares the
independent expected specs and snapshot identity for each source and direction.
"""
import json,shutil
from pathlib import Path
root=Path(__file__).resolve().parents[2];central=root/'conformance/scenarios'
groups={'roundtrip-yaml-to-onto':['all-kinds','code-worker-basic','rules-shorthand','pack-use-and-lock',*[p.name for p in sorted(central.glob('pack-use-and-lock--*'))]],'roundtrip-onto-to-yaml':['all-kinds','code-worker-basic','class-level-rules']}
for group,sources in groups.items():
 for index,source in enumerate(sources):
  name=group if index==0 else group+'--'+source
  original=central/source;out=central/name;out.mkdir(parents=True,exist_ok=True)
  manifest=json.loads((original/'scenario.json').read_text(encoding='utf-8'));manifest.update(id='SC-'+name,expect='ir',frontends=['yaml','onto'],sourceScenario='SC-'+source,conversionFrom='yaml' if group=='roundtrip-yaml-to-onto' else 'onto',verifies=['FR-CNV-03' if group=='roundtrip-yaml-to-onto' else 'FR-CNV-04'],variants=[])
  if index:manifest['parentScenario']='SC-'+group
  else:manifest['variants']=['SC-'+group+'--'+s for s in sources[1:]]
  (out/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8');shutil.copyfile(original/'expected.ir.json',out/'expected.ir.json')
  (out/'intent.md').write_text('# SC-'+name+'\nNative source: SC-'+source+'. The real FEP export is run twice for byte equality; its resolved result is compiled by the target frontend and checked against independent expected specs and original snapshot identity.\n',encoding='utf-8')
  for repo in ['plugness-iac','plugness-onto']:
   shutil.copytree(root/'conformance'/{'plugness-iac':'yaml','plugness-onto':'onto'}[repo]/'scenarios'/source,root/'conformance'/{'plugness-iac':'yaml','plugness-onto':'onto'}[repo]/'scenarios'/name,dirs_exist_ok=True)
  print(name)
