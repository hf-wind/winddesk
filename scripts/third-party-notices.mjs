/**
 * Collect license/notice files for the Windows build's resolved crates and
 * production web dependencies. Only registry packages are included; no
 * private paths, credentials, or personal data enter the generated notice.
 */
import {execFileSync} from 'node:child_process'
import {readFileSync,readdirSync,existsSync,statSync,mkdirSync,writeFileSync} from 'node:fs'
import {dirname,join,resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {createRequire} from 'node:module'
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..')
const metadata=JSON.parse(execFileSync('cargo',['metadata','--format-version','1','--locked','--filter-platform','x86_64-pc-windows-msvc'],{cwd:root,maxBuffer:32*1024*1024,encoding:'utf8'}))
const packages=new Map(metadata.packages.map(p=>[p.id,p]))
const nodes=new Map(metadata.resolve.nodes.map(n=>[n.id,n]))
const app=metadata.packages.find(p=>p.name==='winddesk-desktop'&&!p.source)
if(!app)throw new Error('Desktop package not found')
const seen=new Set(), records=[]
const names=/^(?:LICENSE|LICENCE|COPYING|COPYRIGHT|NOTICE)(?:[._-].*|$)/i
function collect(ecosystem,p,base){
  if(!p.license&&!p.license_file)throw new Error('License missing for '+p.name)
  const files=readdirSync(base).filter(n=>names.test(n)&&statSync(join(base,n)).isFile())
  if(p.license_file&&existsSync(join(base,p.license_file))&&!files.includes(p.license_file))files.push(p.license_file)
  const supplemental=join(root,'docs','licenses','upstream',p.name+'-'+p.version); const texts=files.sort().map(name=>({name,text:readFileSync(join(base,name),'utf8')})); if(existsSync(supplemental))for(const name of readdirSync(supplemental).filter(n=>names.test(n)).sort())texts.push({name:name+' (supplemental upstream copy)',text:readFileSync(join(supplemental,name),'utf8')})
  if(!texts.length)throw new Error('License text missing: '+ecosystem+' '+p.name+' '+p.version)
  records.push({ecosystem,name:p.name,version:p.version,repository:typeof p.repository==="string"?p.repository:undefined,license:typeof p.license==='string'?p.license:JSON.stringify(p.license??'See license file'),texts})
}
function rust(id){
  if(seen.has(id))return;seen.add(id)
  const p=packages.get(id),n=nodes.get(id)
  if(p?.source)collect('Rust',p,dirname(p.manifest_path))
  for(const d of n?.deps??[])if(d.dep_kinds.some(k=>k.kind!== 'dev'))rust(d.pkg)
}
rust(app.id)
const ui=join(root,'apps','desktop','ui')
const uiPackage=JSON.parse(readFileSync(join(ui,'package.json'),'utf8'))
const jsSeen=new Set()
function js(name,parent){
  const req=createRequire(join(parent,'package.json'))
  let path
  try{path=req.resolve(name+'/package.json')}catch{let d=dirname(req.resolve(name));for(;;){const p=join(d,'package.json');if(existsSync(p)&&JSON.parse(readFileSync(p,'utf8')).name===name){path=p;break}const next=dirname(d);if(next===d)break;d=next}}
  if(!path)throw new Error('Cannot locate frontend package '+name)
  const p=JSON.parse(readFileSync(path,'utf8')),base=dirname(path),id=p.name+'@'+p.version
  if(jsSeen.has(id))return;jsSeen.add(id)
  collect('npm',p,base)
  for(const child of Object.keys(p.dependencies??{}))js(child,base)
}
for(const name of Object.keys(uiPackage.dependencies??{}))js(name,ui)
records.sort((a,b)=>a.ecosystem.localeCompare(b.ecosystem)||a.name.localeCompare(b.name)||a.version.localeCompare(b.version))
const out=join(root,'apps','desktop','src-tauri','resources')
mkdirSync(out,{recursive:true})
const text=['WindDesk third-party notices','Generated from the locked Windows x64 dependency graph and frontend production manifests.','These licenses apply to their respective third-party components. Build-time dependencies are conservatively included.','For multi-license packages, the accompanying license texts provide the license options.','Unmodified MPL-2.0 selectors 0.41.0 source: https://crates.io/api/v1/crates/selectors/0.41.0/download (also https://github.com/servo/stylo/tree/34d25f741765a0bdb894f8271852e633299352d8/selectors).','Supplemental upstream provenance: docs/licenses/README.md in the source repository.','']
for(const r of records){text.push('='.repeat(72),r.ecosystem+' '+r.name+' '+r.version,'SPDX: '+r.license+'',r.repository??'','');for(const f of r.texts)text.push('--- '+f.name+' ---',f.text.trim(),'')}
writeFileSync(join(out,'THIRD_PARTY_NOTICES.txt'),text.join('\n')+'\n')
console.log('Notice inventory: '+records.length+' third-party packages')
const copyleft=records.filter(r=>/(?:A?GPL|LGPL)/i.test(r.license))
for(const r of copyleft)console.log('Review license alternative: '+r.name+' '+r.license)
