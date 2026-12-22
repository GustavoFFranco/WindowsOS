let catalogTesting=false;
const inCatalog=()=>tab==='library'||tab==='drafts';
const catalog=(action,options={})=>send('catalog',{action,key:tab,...options});
const isBook=path=>/\.(pdf|epub|mobi|azw3|djvu|cbz|cbr)$/i.test(path);
const lower=s=>s.toLowerCase();
const normalize=s=>lower(s).normalize('NFD').replace(/\p{M}/gu,'');
const basename=s=>s.split(/[\\/]/).pop();
const hasCatalog=()=>Object.values(db.access||{}).some(v=>v.on)||!!db.catalog?.folders.length;
let busy=false,scanAgain=false,missing=new Set(),issues=[];
function migrateCatalog(){
 db.access??={};db.access.library??={on:false};db.access.drafts??={on:false};
 if(db.catalog)return false;
 // The active profile wins ties. Keep all unique paths and manual exclusions.
 const sources=[p(),...db.profiles.filter(x=>x!==p())];
 const preferred=sources.find(x=>x.files?.length||x.folders?.length||x.shelves?.length)||p();
 const layout={size:32,gap:12,zoom:100,sort:'name',...preferred.layout};
 const a=db.catalog={files:[],folders:[],shelves:[],ignored:[],layout,draftSort:layout.sort,
  mainShelf:preferred.mainShelf||'',theme:preferred.focusTheme||'dark'};
 const files=new Map(),folders=new Map(),ignored=new Set(),shelves=new Set();
 for(const source of sources){
  for(const name of source.shelves||[])shelves.add(name);
  for(const item of source.files||[]){
   const key=lower(item.path);
   if(!files.has(key))files.set(key,item);
   else if(!files.get(key).shelf&&item.shelf)files.get(key).shelf=item.shelf;
   if(item.shelf)shelves.add(item.shelf);
  }
  for(const dir of source.folders||[]){
   if(!folders.has(lower(dir.path)))folders.set(lower(dir.path),dir);
   if(dir.shelf)shelves.add(dir.shelf);
  }
  for(const path of source.ignored||[])ignored.add(lower(path));
  for(const key of ['files','folders','shelves','ignored','layout','mainShelf'])delete source[key];
 }
 a.files=[...files.values()];a.folders=[...folders.values()];a.shelves=[...shelves];
 a.ignored=[...ignored].filter(key=>!files.has(key));
 return true;
}
function initCatalog(normalized){
 const changed=migrateCatalog();
 if(changed||normalized)save();
 for(const [key,v] of Object.entries(db.access))if(v.on)catalog('access',{key,...v});
 catalog('watch',{on:hasCatalog()});
 const monitor=()=>{if(db.catalog.folders.length&&!busy)scan()};
 monitor();setInterval(monitor,60000);
}
function scan(){
 if(busy){scanAgain=true;return}
 busy=true;
 const a=db.catalog;
 catalog('scan',{folders:a.folders.map(f=>f.path),known:a.files.map(f=>f.path)});
}
function addFiles(a,entries,manual){
 if(!entries.length)return 0;
 const seen=new Set(a.files.map(f=>lower(f.path))),skip=new Set(a.ignored);
 let count=0,bytes=new TextEncoder().encode(JSON.stringify(db)).length;
 for(const {path,shelf} of entries){
  let id=lower(path);
  if(seen.has(id)||(!manual&&skip.has(id)))continue;
  if(a.files.length>=4000){toast('Limite de 4.000 arquivos na coleção.');break}
  bytes+=new TextEncoder().encode(JSON.stringify({path,name:basename(path),shelf,added:Date.now()})).length+20;
  if(bytes>1320000){toast('Armazenamento cheio. Reduza a coleção para continuar.');break}
  seen.add(id);skip.delete(id);
  a.files.push({path,name:basename(path),shelf:a.shelves.includes(shelf)?shelf:'',added:Date.now()});
  count++;
 }
 a.ignored=[...skip];return count;
}
function catalogMessage(m){
 const a=db.catalog;
 if(m.action==='position'){Object.assign(db.access[m.key],{x:m.x,y:m.y});save();return}
 if(m.action==='sidebar'||m.action==='wide'){
  document.body.classList.toggle('floating',m.action==='sidebar');
  if(m.key)draw(m.key);return
 }
 if(!a)return;
 if(m.action==='failure'){busy=false;scanAgain=false;toast(m.text);return}
 if(m.action==='folder'){
  if(!a.folders.some(f=>lower(f.path)===lower(m.path)))a.folders.push({path:m.path,shelf:m.shelf});
  catalog('watch',{on:true});save();scan();
  if(inCatalog())draw();return
 }
 if(m.action==='pick'){
  if(m.replace){
   const item=a.files.find(f=>f.path===m.replace),path=m.paths[0];
   if(!item||!path)return;
   if(a.files.some(f=>f!==item&&lower(f.path)===lower(path)))return toast('Este arquivo já está na coleção.');
   missing.delete(item.path);missing.delete(path);
   a.ignored=a.ignored.filter(id=>id!==lower(path));
   Object.assign(item,{path,name:basename(path)});
  }else{
   const n=addFiles(a,m.paths.map(path=>({path,shelf:m.shelf})),true);
   toast(n?`${n} adicionado(s) à coleção.`:'Nenhum arquivo novo.');
  }
  save()
 }else if(m.action==='scan'){
  busy=false;
  if(scanAgain){scanAgain=false;scan();return}
  const changed=missing.size!==m.missing.length||m.missing.some(path=>!missing.has(path))||issues.length!==m.errors.length;
  missing=new Set(m.missing);issues=m.errors;
  const folders=new Map(a.folders.map(f=>[f.path,f.shelf]));
  const entries=m.files.filter(f=>folders.has(f.folder)).map(f=>({path:f.path,shelf:folders.get(f.folder)}));
  if(addFiles(a,entries,false))save();else if(!changed)return;
 }
 if(inCatalog())paintBooks();
}
const shelfList=a=>Object.fromEntries(a.shelves.map(s=>[s,s]));
const accessLabel=key=>db.access[key].on?'Desafixar atalho':'Fixar atalho';
let pageIndex=0;
function catalogScreen(){
 const a=db.catalog,books=tab==='library';pageIndex=0;
 if(a.files.length&&!a.folders.length&&!catalogTesting)scan();
 const cfg=a.layout;
 const slider=(k,label,min,max,step)=>`<label>${label} <output id="${k}Out">${cfg[k]}</output><input type="range" data-range="${k}" min="${min}" max="${max}" step="${step}" value="${cfg[k]}"></label>`;
 return `<div class="catalog-tools">
 ${btn('lib:pick',books?'＋ Livros':'＋ Arquivos','primary')}
 ${books?btn('lib:folder','Adicionar pasta')+btn('lib:refresh','Atualizar'):btn('lib:notepad','Bloco de Notas')}
 ${btn('lib:access',accessLabel(tab))}${btn('lib:above',db.access[tab].above?'Sobre janelas ✓':'Sobre janelas')}${btn('lib:wide','Expandir','wide')}
 </div>
 <div class="find"><input id="query" type="search" placeholder="Pesquisar ${books?'livros e apostilas':'rascunhos'}" aria-label="Pesquisar">
 ${books?`<select id="shelf" aria-label="Estante">${opt({'':'Todas as estantes',...shelfList(a)},a.mainShelf||'')}</select>`:''}
 <select id="sort" aria-label="Ordenar">${opt({name:'Nome A–Z',new:'Mais recentes',old:'Mais antigos'},books?cfg.sort:a.draftSort)}</select></div>
 ${books?`<details class="customize"><summary>Estantes e aparência</summary>
 <div class="find">${field('subject','Nova estante','','text',42)}${btn('lib:create','Criar')}${select('principal','Estante principal',{'':'Todas as estantes',...shelfList(a)},a.mainShelf||'')}</div>
 <div class="find">${slider('size','Tamanho',24,54,2)}${slider('gap','Espaço',6,36,2)}${slider('zoom','Zoom (%)',75,140,5)}</div>
 ${a.folders.map((f,i)=>`<div class="item row"><span>${esc(f.path)} · ${esc(f.shelf||'Geral')}</span>${btn('lib:folder-'+i,'Parar de acompanhar')}</div>`).join('')}
 <p class="hint">A pasta é verificada a cada minuto, sem subpastas. Parar mantém os livros já adicionados.</p></details>`:''}
 <div class="catalog-status"><span id="info"></span><span>Clique para abrir · Botão direito para opções</span></div><div id="shelves"></div><div id="pages" class="row"></div><dialog id="edition"></dialog>`;
}
function paintBooks(){
 const a=db.catalog,books=tab==='library',target=$('#shelves');if(!target)return;
 const q=normalize($('#query').value),cfg=a.layout,shelf=$('#shelf')?.value;
 let rows=a.files.map((f,i)=>({f,i})).filter(({f})=>isBook(f.path)===books&&(!shelf||shelf===f.shelf)&&normalize(f.name+' '+(f.shelf||'')).includes(q));
 const sort=books?cfg.sort:a.draftSort;
 const compare=new Intl.Collator('pt-BR',{numeric:true,sensitivity:'base'});
 rows.sort(({f:x},{f:y})=>sort==='name'?compare.compare(x.name,y.name):((x.added||0)-(y.added||0))*(sort==='new'?-1:1));
 const pages=Math.ceil(rows.length/96);
 pageIndex=Math.min(pageIndex,Math.max(0,pages-1));
 $('#pages').innerHTML=pages>1?(pageIndex?btn('lib:prev','Anterior'):'')+`<small>${pageIndex+1} de ${pages}</small>`+(pageIndex+1<pages?btn('lib:next','Próxima'):''):'';
 $('#info').textContent=`${rows.length} ${books?'na biblioteca':'em rascunhos'}${issues.length?' · Verifique o acesso ou o limite da pasta':''}`;
 target.style.cssText=`--spine:${cfg.size*cfg.zoom/100}px;--gap:${cfg.gap*cfg.zoom/100}px;--height:${(95+cfg.size*1.45)*cfg.zoom/100}px`;
 const groups=new Map();
 for(const {f,i} of rows.slice(pageIndex*96,pageIndex*96+96)){
  const title=f.name.replace(/\.[^.]+$/,''),ext=f.path.split('.').pop().toUpperCase();
  const absent=missing.has(f.path);
  const name=books?f.shelf||'Geral':'Documentos';
  if(!groups.has(name))groups.set(name,[]);
  const guide=f.guide??/apostila|caderno|material de estudo/i.test(title);
  const type=guide?'Apostila':ext;
  const style=['#405d85','#73558c','#326960','#9a583e','#555497','#3c697a','#864866'][i%7];
  groups.get(name).push(`<button class="${books?'spine':'draft'} ${guide?'guide':''}" data-a="lib:openitem-${i}" data-index="${i}" title="${esc(f.name)}${absent?' · Arquivo ausente':''}" style="--cover:${style}">
  ${books?`<span class="volume">${icon(guide?'notes':'book')}<b>${esc(title)}</b><i>${absent?'!':esc(type==='Apostila'?'A':type.slice(0,3))}</i></span>`:
   `${icon('notes')}<b>${esc(title)}</b><small>${absent?'Localizar':esc(ext)}</small>`}</button>`);
 }
 target.innerHTML=[...groups].map(([name,items])=>`<h2>${esc(name)}</h2><div class="${books?'shelf-row':'drafts'}">${items.join('')}</div>`).join('')||
 `<div class="empty">${icon(books?'book':'notes')}<h2>${q?'Nenhum resultado':books?'Sua estante está vazia':'Organize seus rascunhos'}</h2><p>${q?'Tente outro nome.':books?'Adicione livros digitais, PDFs ou uma pasta para acompanhar.':'Adicione textos, documentos do Word, planilhas e imagens.'}</p></div>`;
}
function catalogAction(action){
 const a=db.catalog,books=tab==='library',shelf=$('#shelf')?.value||'';
 const [cmd,num]=action.split('-'),i=Number(num),file=a.files[i],dlg=$('#edition');
 switch(cmd){
 case 'above':{
  const v=db.access[tab];v.above=!v.above;if(v.above)v.on=true;
  catalog('access',v);catalog('watch',{on:hasCatalog()});save();draw();return}
 case 'access':{
  const v=db.access[tab];v.on=!v.on;
  catalog('access',v);catalog('watch',{on:hasCatalog()});save();
  $('[data-a="lib:access"]').textContent=accessLabel(tab);
  if(v.on)toast('Atalho fixado. Arraste para mudar a posição.');return}
 case 'wide':case 'notepad':catalog(cmd);return;
 case 'pick':catalog('pick',{shelf});return;
 case 'folder':
  if(!Number.isInteger(i)){catalog('folder',{shelf});return}
  a.folders.splice(i,1);catalog('watch',{on:hasCatalog()});save();draw();return;
 case 'refresh':scan();toast('Verificando arquivos…');return;
 case 'create':{
  const name=value('subject');
  if(!name||['geral','__proto__'].includes(lower(name))||a.shelves.some(x=>normalize(x)===normalize(name)))throw Error('Escolha um nome novo para a estante.');
  a.shelves.push(name);save();draw();$('#shelf').value=name;break}
 case 'next':pageIndex++;break;
 case 'prev':pageIndex--;break;
 case 'openitem':
  if(!file)return;
  if(missing.has(file.path)){catalogAction('item-'+i);return}
  send('open',{path:file.path});if(isBook(file.path)&&!catalogTesting){file.opened=Date.now();save()}return;
 case 'item':
  if(!file)return;
  dlg.innerHTML=`<h2>${esc(file.name)}</h2><p>${esc(file.path)}</p><p class="hint">${missing.has(file.path)?'Arquivo ausente. Localize a nova cópia.':file.added?'Adicionado em '+new Date(file.added).toLocaleDateString('pt-BR'):'Importado da biblioteca anterior'}</p>
  ${books?select('move','Estante',{'':'Geral',...shelfList(a)},file.shelf||'')+select('kind','Material',{book:'Livro',guide:'Apostila'},(file.guide??/apostila|caderno|material de estudo/i.test(file.name))?'guide':'book'):''}
  <div class="row">${btn('lib:open-'+i,'Abrir','primary')}${books?btn('lib:apply-'+i,'Salvar'):''}${btn('lib:locate-'+i,'Localizar')}${btn('lib:remove-'+i,'Remover','red')}${btn('lib:close','Fechar')}</div>`;
  dlg.showModal();return;
 case 'open':send('open',{path:file.path});dlg.close();return;
 case 'apply':file.shelf=$('#move').value;file.guide=$('#kind').value==='guide';save();dlg.close();break;
 case 'locate':catalog('pick',{replace:file.path});dlg.close();return;
 case 'remove':
  if(!confirm('Remover o atalho da coleção? O arquivo original será mantido.'))return;
  if(books)a.ignored.push(lower(file.path));
  a.files.splice(i,1);save();dlg.close();break;
 case 'close':dlg.close();return
 }
 paintBooks();
}
document.addEventListener('input',e=>{
 if(!inCatalog())return;
 const k=e.target.dataset.range;
 if(k){db.catalog.layout[k]=+e.target.value;$('#'+k+'Out').textContent=e.target.value;paintBooks()}
 if(e.target.id==='query'){pageIndex=0;paintBooks()}
});
document.addEventListener('change',e=>{
 if(!inCatalog())return;
 const el=e.target;
 if(el.id==='catalogTheme'){db.catalog.theme=el.value;save();focusTheme()}
 if(el.id==='principal'){db.catalog.mainShelf=el.value;save()}
 if(el.dataset.range)save();
 if(el.id==='sort'){if(tab==='library')db.catalog.layout.sort=el.value;else db.catalog.draftSort=el.value;save()}
 if(['shelf','sort'].includes(el.id)){pageIndex=0;paintBooks()}
});
function testMigration(){
 const original=db;
 const first=profile('A'),second=profile('B');
 Object.assign(first,{files:[{path:'C:\\BOOK.pdf',name:'A'},{path:'C:\\Nota.txt',name:'Nota'}],
  folders:[{path:'C:\\Livros',shelf:'A'}],shelves:['A'],ignored:['c:\\skip.pdf']});
 Object.assign(second,{files:[{path:'c:\\book.PDF',name:'B',shelf:'B',guide:true}],
  folders:[{path:'c:\\livros',shelf:'B'}],shelves:['B'],mainShelf:'B',layout:{size:42,gap:20,zoom:120,sort:'new'}});
 db={profiles:[first,second],active:1,widgets:[],access:{library:{on:true,x:42,y:3}}};
 if(!migrateCatalog()||migrateCatalog())throw Error('migração repetida');
 const a=db.catalog;
 if(a.files.length!==2||a.files[0].name!=='B'||!a.files[0].guide||a.folders.length!==1||a.shelves.length!==2||
  a.layout.size!==42||a.mainShelf!=='B'||db.access.library.x!==42||first.files||second.files)throw Error('migração');
 if(addFiles(a,[{path:'C:\\SKIP.pdf'}],false))throw Error('exclusões da pasta');
 db.active=0;
 if(db.catalog!==a||a.files.length!==2)throw Error('catálogo por perfil');
 const one={type:'foco',pin:true},two={type:'foco',pin:true},other={type:'foco',pin:true,profile:second.id};
 db.widgets=[one,two,other];
 if(!normalizeFocusPins()||two.pin||!allowed(one)||allowed(other))throw Error('duplicata legada');
 db.active=1;
 if(allowed(one)||!allowed(other)||db.widgets.filter(allowed).length!==1)throw Error('foco do perfil');
 db=original;migrateCatalog();
}
function testCatalog(){
 catalogTesting=true;
 const a=db.catalog;
 const names=['O pequeno príncipe','Odisseia','A volta ao mundo','A ilha do tesouro','Memórias póstumas','Dom Casmurro','A máquina do tempo','O livro da selva','A arte da guerra','A metamorfose','Frankenstein','Orgulho e preconceito','O cortiço','O alienista','Apostila de gramática','Inglês em uso','Vocabulário','Caderno de exercícios','Verbos irregulares','Leitura e escrita','Redação','Gramática prática'];
 a.shelves=['Literatura','Inglês'];
 const entries=names.map((n,i)=>({path:'C:\\Exemplos\\'+n+'.pdf',shelf:i<14?'Literatura':'Inglês'}));
 entries.push(...['Planejamento.xlsx','Ideias.txt','Revisão de texto.docx'].map(n=>({path:'C:\\Exemplos\\'+n})));
 addFiles(a,entries,true);addFiles(a,entries,false);
 handle({op:'open',page:'library'});
 if($('#profile')||tab!=='library')throw Error('entrada direta');
 if(a.files.length!==25||document.querySelectorAll('.spine').length!==22)throw Error('separação');
 const book=document.querySelector('.spine');
 book.click();
 if($('#edition').open)throw Error('abertura direta');
 const before=JSON.stringify(a.files);
 book.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}));
 if(!$('#edition').open)throw Error('menu de livro');
 $('#kind').value='guide';$('#move').value='Inglês';
 $('#edition h2').click();
 if(!$('#edition').open)throw Error('clique dentro da edição');
 $('#edition').dispatchEvent(new MouseEvent('click',{bubbles:true,clientX:0,clientY:0}));
 if($('#edition').open||JSON.stringify(a.files)!==before)throw Error('fechar ao clicar fora');
 book.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}));
 $('#kind').value='guide';handle({op:'deactivated'});
 if($('#edition').open||JSON.stringify(a.files)!==before)throw Error('desativar janela');
 book.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}));
 $('#kind').value='guide';$('#move').value='Inglês';$('#edition [data-a^="lib:apply"]').click();
 if(!a.files[book.dataset.index].guide||a.files[book.dataset.index].shelf!=='Inglês')throw Error('salvar ajustes');
 a.files=JSON.parse(before);

 $('#query').value='PRINCIPE';paintBooks();
 if(document.querySelectorAll('.spine').length!==1)throw Error('busca');
 handle({op:'open',page:'drafts'});
 if($('#profile')||document.querySelectorAll('.draft').length!==3)throw Error('rascunhos');
 $('.draft').click();
 handle({op:'open',page:'widgets'});
 if($('#profile')||tab!=='widgets')throw Error('entrada widgets');
 draw('library');
}

document.addEventListener('contextmenu',e=>{
 const item=e.target.closest('.spine,.draft');
 if(!item||!inCatalog()||$('#edition').open)return;
 e.preventDefault();
 catalogAction('item-'+item.dataset.index);
});
document.addEventListener('click',e=>{
 const dialog=e.target;
 if(dialog instanceof HTMLDialogElement && dialog.id==='edition'){
  const r=dialog.getBoundingClientRect();
  if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dialog.close();
 }
});
