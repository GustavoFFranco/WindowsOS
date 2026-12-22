// Local gallery and desktop. Only the main WindowsOS window commits shared state.
let role='widgets',category='Todos',search='',selected='',layout=null,feed={},tools={},art={},ui={};
const childApp=()=>role==='study'||role==='library';
const catalogWidgets={
 calendar:['Calendário','Essenciais','M','E787','Mês e próximos compromissos'],
 headphones:['Fones Bluetooth','Sistema','P','E7F6','Conexão e carga do fone'],
 market:['Bolsa e moedas','Finanças','M','E9D9','Cotações e histórico recente'],
 notes:['Notas','Produtividade','P','E70B','Sua anotação rápida'],
 kanban:['Kanban','Produtividade','M','E8FD','A fazer, aguardando e concluído'],
 usage:['Tempo de uso','Sistema','M','E916','Atividade de hoje e da semana'],
 music:['Música','Mídia','M','E8D6','Capa e controles do Windows'],
 photos:['Fotos','Mídia','P','EB9F','Álbum com troca automática'],
 media:['Central multimídia','Mídia','M','E714','Música, podcasts e TV'],
 tasks:['Tarefas','Produtividade','P','E73A','Marque itens como concluídos'],
 games:['Jogos','Mídia','M','E7FC','Atalhos e últimos jogos abertos'],
 world:['Relógio mundial','Essenciais','M','E909','Quatro fusos com hora local'],
 weather:['Clima','Essenciais','M','E706','Agora e próximas horas'],
 battery:['Bateria','Sistema','P','E83F','Energia do computador'],
 performance:['Desempenho','Sistema','M','E950','CPU e memória física'],
 storage:['Armazenamento','Sistema','M','EDA2','Espaço livre no disco do sistema'],
 network:['Rede','Sistema','M','E839','Adaptadores e velocidade do link'],
 devices:['Dispositivos','Sistema','M','E702','Acessórios e baterias'],
 reading:['Leitura recente','Estudos','M','E736','Livros abertos na Biblioteca'],
 shortcuts:['Atalhos','Essenciais','M','E71D','Aplicativos e sites favoritos'],
 recent:['Documentos','Produtividade','M','E8A5','Últimas alterações em Documentos'],
 downloads:['Downloads','Produtividade','M','E896','Arquivos e imagens recentes'],
 water:['Hidratação','Essenciais','P','E9CE','Contador diário de copos'],
 converter:['Conversor','Produtividade','M','E8EF','Distância, peso e temperatura'],
 clipboard:['Área de transferência','Produtividade','M','E77F','Consultar texto sob demanda'],
 mail:['E-mail','Produtividade','P','E715','Escrever ou abrir seu webmail'],
};
const reference=Object.keys(catalogWidgets).slice(0,14);
const desk=()=>db.desk??={items:[],links:{}};
const glyph=g=>`<i class="symbol" aria-hidden="true">&#x${g};</i>`;
const currentCard=id=>desk().items.find(t=>t.id===id);
const deskBtn=(id,text,cls='')=>btn('desk:'+id,text,cls);
function appNav(){
 const keys=inCatalog()?['library','drafts']:['widgets','mine','create'].includes(tab)?['widgets','mine','create']:['study','apps','books','links'];
 const label=inCatalog()?'Biblioteca':keys[0]==='widgets'?'Widgets':'Modo Foco';
 const ids={library:'E736',drafts:'E70B',study:'E916',books:'E82D',links:'E71B',apps:'E71D',widgets:'ECA5',mine:'E8A9',create:'E710'};
 return `<div class="app-heading" data-move>${glyph(ids[keys[0]])}<strong>${label}</strong></div>
 <nav>${keys.map(k=>`<button class="app-link ${k===tab?'active':''}" data-a="nav:${k}">${glyph(ids[k])}${nav[k]}</button>`).join('')}</nav>
 <div class="app-gap" data-move></div>
 ${keys[0]==='widgets'?'<small>OUTRAS OPÇÕES</small>'+btn('classic','Cartões clássicos')+deskBtn('sidebar','Painel lateral'):''}
 <div class="exit-hint">Esc para recolher</div>`
}
document.addEventListener('keydown',ev=>{
 if(ev.key!=='Escape'||mini||$('dialog[open]'))return;
 if(selected&&tab==='widgets'){selected='';paintGallery();return}
 send('window',{action:'hide'})
});
document.addEventListener('mousedown',ev=>{
 if(mini||ev.button!==0||ev.target.closest('button,input,select,textarea,dialog'))return;
 if(ev.target.closest('[data-move],h1')||ev.clientY<9)send('window',{action:'move'});
 else if(ev.clientX>innerWidth-24&&ev.clientY>innerHeight-24)send('window',{action:'resize'})
});
function galleryView(){
 const categories=['Todos','Na mesa',...new Set(Object.values(catalogWidgets).map(v=>v[1]))];
 return `<div class="gallery-actions"><input id="searchCards" type="search" placeholder="Buscar widgets" aria-label="Buscar widgets" value="${esc(search)}">
 ${deskBtn('preset','Adicionar os 14','primary')}${deskBtn('undo','Desfazer disposição')}
 </div><div id="filters">${categories.map(c=>deskBtn('filter:'+c,c,c===category?'active':'')).join('')}</div>
 <div id="settings-card"></div><div class="gallery-bottom">
 <span id="count"></span>${deskBtn('align','Organizar')+deskBtn('screen','Trocar monitor')+deskBtn('lock',db.locked?'Desbloquear':'Bloquear posições')}</div>
 <div class="gallery-grid" id="gallery-grid"></div>`
}
function paintGallery(){
 if(!$('#gallery-grid'))return;
 $('#count').textContent=desk().items.length+' na mesa';
 $('[data-a="desk:undo"]').hidden=!desk().previous;
 $('#searchCards').oninput=e=>{search=e.target.value;paintGallery()};
 const grid=$('#gallery-grid');
 grid.innerHTML=Object.entries(catalogWidgets).filter(([id,w])=>(category==='Todos'||category===w[1]||category==='Na mesa'&&currentCard(id))&&normalize(w.join(' ')).includes(normalize(search))).map(([id,[name,cat,size,g,desc]])=>{
  const added=currentCard(id);
  return `<article class="choice ${added?'chosen':''}"><button data-a="desk:edit:${id}" class="choice-top"><span class="badge ${cat}">${glyph(g)}</span><strong>${name}</strong><small>${desc}</small></button>
  <footer><div class="sizes">${['P','M','G'].map(s=>deskBtn('size:'+id+':'+s,s,((added||desk().prefs?.[id])?.size||size)===s?'active':'')).join('')}</div>
  ${deskBtn('toggle:'+id,added?'Retirar':'Adicionar',added?'added':'')}</footer></article>`
 }).join('')||'<p>Nenhum widget encontrado.</p>';
 const panel=$('#settings-card');
 if(!selected){panel.innerHTML='';return}
 const [name,,,g,desc]=catalogWidgets[selected],d=desk();
 const actions={photos:'photos',weather:'weather',tasks:'tasks',kanban:'tasks',notes:'note',calendar:'calendar',battery:'battery'};
 const hints={usage:'Conta intervalos de uso com interação recente enquanto o widget está na mesa. Guarda só os totais por hora neste PC.',market:'Consulta brapi e AwesomeAPI a cada 15 minutos. As cotações podem ter atraso. O IBOV requer uma chave na variável de ambiente WINDOWS_OS_BRAPI_TOKEN.',clipboard:'O conteúdo só aparece ao clicar em Ler. Ele não é salvo pelo WindowsOS.',reading:'Clique em um livro na Biblioteca para incluí-lo na lista.',games:'Escolha o executável ou atalho do jogo. Jogados lista os abertos aqui.',media:'Use aplicativos instalados ou links HTTPS para as suas estações favoritas.'};
 let content=actions[selected]?deskBtn('native:'+actions[selected],'Abrir opções'):'';
 if(['games','shortcuts','media','mail'].includes(selected)){
  const groups=selected==='games'?['Triple A','Indies']:selected==='media'?['Música','Podcasts','TV']:['Favoritos'];
  content=`<div class="link-add">${groups.length>1?select('group','Grupo',Object.fromEntries(groups.map(x=>[x,x])),groups[0]):''}
   ${selected!=='mail'?deskBtn('file:'+selected,'Escolher app'):''}${field('linkName','Nome','','text',42)}${field('linkUrl','Link HTTPS','','url',2048)}
   ${deskBtn('link:'+selected,'Salvar link')}</div>`+(d.links[selected]||[]).map((l,i)=>`<div class="link-row"><div class="row"><span>${esc(l.name)} · ${esc(l.group)}</span>
     ${['media','games'].includes(selected)?deskBtn('cover:'+selected+':'+i,'Escolher capa'):''}
     ${deskBtn('unlink:'+selected+':'+i,'Remover')}</div>
     ${selected==='games'?`<div class="game-fields">${field('gameTitle'+i,'Título',l.name,'text',48)}${field('gameDetails'+i,'Gênero e preço (opcional)',l.details,'text',50)}${field('gameScore'+i,'Nota (0 a 100)',l.score,'number') }${deskBtn('details:games:'+i,'Salvar')}</div>`:''}</div>`).join('');
 }
 if(selected==='market')content=['IBOV','PETR4','USD-BRL','VALE3','EUR-BRL','ITUB4','MGLU3'].map(s=>deskBtn('ticker:'+s,s,watchlist().includes(s)?'active':'')).join(' ');
 if(selected==='world')content=`<div class="world-select">${cities().map((x,i)=>select('zone'+i,'Cidade '+(i+1),zones,x)).join('')}${deskBtn('zones','Salvar')}</div>`;
 panel.innerHTML=`<section><div class="row"><h2>${glyph(g)} ${name}</h2>${deskBtn('back','Voltar')}</div><p>${hints[selected]||desc}</p>${content}</section>`
}
const zones={'America/Sao_Paulo':'Brasília','America/New_York':'Nova York','Europe/London':'Londres','Asia/Tokyo':'Tóquio','Europe/Lisbon':'Lisboa','Europe/Paris':'Paris','America/Manaus':'Manaus','America/Los_Angeles':'Los Angeles','Australia/Sydney':'Sydney','Asia/Dubai':'Dubai','Europe/Rome':'Roma','Asia/Shanghai':'Xangai'};
function cities(){return (layout||desk()).cities||Object.keys(zones).slice(0,4)}
function watchlist(){return (layout||desk()).tickers||['PETR4','USD-BRL','VALE3']}
function keepLayout(){desk().previous=structuredClone(desk().items)}
function preset(){
 keepLayout();
 const extras=desk().items.filter(x=>!reference.includes(x.id));
 desk().items=[...reference.map(id=>({id,size:catalogWidgets[id][2]})),...extras];
}
function deskAction(action){
 const [,cmd,id,v]=action.split(':'),d=desk();
 switch(cmd){
 case 'filter':category=id;selected='';draw();return;
 case 'sidebar':send('native',{action:'sidebar'});return;
 case 'back':selected='';paintGallery();return;
 case 'edit':selected=id;paintGallery();main.scrollTop=0;return;
 case 'native':send('native',{action:id});return;
 case 'lock':act('lock');return;
 case 'screen':send('next-screen',{screen:d.screen||''});return;
 case 'file':send('pick-link',{id,group:$('#group')?.value||'Favoritos'});return;
 case 'link':{
  if(!value('linkName'))throw Error('Dê um nome ao atalho.');
  return changeDesk({action:'link',id,name:value('linkName'),path:https(value('linkUrl')),group:$('#group')?.value||'Favoritos'})
 }
 case 'cover':send('pick-cover',{id,index:+v});return;
 case 'details':{
  const score=value('gameScore'+v),name=value('gameTitle'+v);
  if(!name||score&&(!Number.isInteger(+score)||+score<0||+score>100))throw Error('Digite um título e uma nota de 0 a 100 ou deixe a nota em branco.');
  Object.assign(d.links.games[+v],{name,details:value('gameDetails'+v),score});break
 }
 case 'unlink':d.links[id].splice(+v,1);break;
 case 'zones':d.cities=[0,1,2,3].map(i=>value('zone'+i));break;
 case 'ticker':{let a=watchlist();d.tickers=a.includes(id)?a.filter(t=>t!==id):[...a,id];break}
 case 'toggle':
  keepLayout();
  if(currentCard(id))d.items=d.items.filter(t=>t.id!==id);
  else d.items.push({id,size:d.prefs?.[id]?.size||catalogWidgets[id][2]});
  break;
 case 'size':
  d.prefs??={};d.prefs[id]={size:v};
  if(currentCard(id)){keepLayout();currentCard(id).size=v}
  break;
 case 'align':keepLayout();d.items.forEach(t=>{delete t.x;delete t.y});break;
 case 'preset':preset();category='Todos';selected='';search='';break;
 case 'undo':if(d.previous){d.items=d.previous;delete d.previous}break;
 }
 save();applyDesk();if(cmd==='preset')draw();else paintGallery()
}
function changeDesk(m){
 const d=desk(),card=currentCard(m.id);
 switch(m.action){
 case 'screen':d.screen=m.screen;toast('Monitor '+m.number);break;
 case 'edit':selected=m.id;draw('widgets');return;
 case 'move':if(!card||db.locked)return;keepLayout();Object.assign(card,{x:m.x,y:m.y});d.items=[card,...d.items.filter(t=>t!==card)];break;
 case 'water':d.water=m.water;break;
 case 'cover':if(d.links[m.id]?.[m.index])d.links[m.id][m.index].cover=m.key;break;
 case 'recent':{const game=d.links.games?.find(g=>g.path===m.path);if(game)game.played=Date.now();break}
 case 'link':{
  const list=d.links[m.id]??=[];
  if(list.length>=32)throw Error('Até 32 atalhos por widget.');
  if(!list.some(l=>l.path===m.path&&l.group===m.group))list.push({name:m.name,group:m.group,path:m.path});
  break
 }
 case 'remove':if(card)deskAction('desk:toggle:'+m.id);return;
 default:if(['P','M','G'].includes(m.action))deskAction('desk:size:'+m.id+':'+m.action);return
 }
 save();applyDesk();if(m.action!=='move')paintGallery()
}
function applyDesk(){
 const d=desk();
 send('desk',{enabled:!!d.items.length,items:d.items,screen:d.screen||'',links:d.links,locked:!!db.locked,cities:d.cities,tickers:d.tickers,water:d.water,last:d.last,
  reading:(db.catalog?.files||[]).filter(x=>x.opened&&isBook(x.path)).sort((a,b)=>b.opened-a.opened).slice(0,6).map(x=>({name:x.name,path:x.path}))})
}
// Pack the same logical cells at every DPI. A manual position takes precedence over auto-placement.
function pack(items,width,height){
 const reserved=46,band=height*(window.devicePixelRatio||1)<870?6:5;
 for(let unit=Math.min(178,Math.floor((height-reserved)/(band===6?4.28:5.34)));unit>=44;unit--){
  const gap=Math.round(unit*.08),step=unit+gap;
  const cols=Math.floor((width-24+gap)/step),rows=Math.floor((height-reserved+gap)/step);
  const cells=new Set(),boxes=[];
  for(const t of items){
   const w=t.size==='P'?1:2,h=t.size==='G'?2:1;
   let found=false;
   const tryCell=(x,y)=>{
    if(x<0||y<0||x+w>cols||y+h>rows)return false;
    for(let a=x;a<x+w;a++)for(let b=y;b<y+h;b++)if(cells.has(b*cols+a))return false;
    for(let a=x;a<x+w;a++)for(let b=y;b<y+h;b++)cells.add(b*cols+a);
    boxes.push({id:t.id,size:t.size,x:12+x*step,y:9+y*step,w:w*step-gap,h:h*step-gap,radius:Math.round(unit*.135),unit,step});
    return true
   };
   if(Number.isInteger(t.x))found=tryCell(Math.min(cols-w,t.x),Math.min(rows-h,t.y));
   for(let page=0;page<cols&&!found;page+=band)
    for(let y=0;y<rows&&!found;y++)
     for(let x=page;x+w<=Math.min(page+band,cols)&&!found;x++)found=tryCell(x,y);
   if(!found)break;
  }
  if(boxes.length===items.length)return boxes
 }
 return []
}

let boxes=[],drag=null,refreshID=0;
function clipShapes(){
 const d=devicePixelRatio;
 send('shapes',{boxes:boxes.map(({id,x,y,w,h,radius})=>({id,x:Math.round(x*d),y:Math.round(y*d),w:Math.round(w*d),h:Math.round(h*d),radius:Math.round(radius*d)}))})
}
function mountDesk(data){
 document.body.className='mini desk';layout=data;
 refreshDesk();
 window.addEventListener('resize',refreshDesk);
 main.addEventListener('contextmenu',e=>{
  e.preventDefault();const id=e.target.closest('article')?.dataset.id;if(id)send('options',{id})
 });
 main.addEventListener('pointerdown',e=>{
  const t=e.target.closest('article');
  if(!t||e.button!==0||e.target.closest('button,input,select')||layout.locked)return;
  const b=boxes.find(x=>x.id===t.dataset.id);
  drag={node:t,b,x:e.clientX-b.x,y:e.clientY-b.y};t.setPointerCapture(e.pointerId)
 });
 main.addEventListener('pointermove',e=>{
  if(!drag)return;
  const {node,b,x,y}=drag,dx=e.clientX-x,dy=e.clientY-y;
  if(!drag.moved&&Math.abs(dx-b.x)+Math.abs(dy-b.y)<6)return;
  drag.moved=true;
  b.x=Math.round(Math.max(0,Math.min(innerWidth-b.w,dx)));b.y=Math.round(Math.max(0,Math.min(innerHeight-b.h,dy)));
  node.style.left=b.x+'px';node.style.top=b.y+'px';node.style.zIndex='3';
  if(!refreshID)refreshID=requestAnimationFrame(()=>{refreshID=0;clipShapes()})
 });
 main.addEventListener('lostpointercapture',()=>{
  if(drag?.moved){
   const {b}=drag;
   send('desk-change',{action:'move',id:b.id,x:Math.max(0,Math.round((b.x-12)/b.step)),y:Math.max(0,Math.round((b.y-9)/b.step))})
  }
  drag=null
 });
 main.addEventListener('click',e=>{
  const el=e.target.closest('[data-do]');if(el)boardAction(el.dataset.do,el.closest('article').dataset.id)
 });
 main.addEventListener('change',e=>{
  if(e.target.classList.contains('seek'))send('gallery',{action:'seek',fraction:+e.target.value/1000,source:e.target.dataset.source});
  if(e.target.id==='convertUnit')convert()
 });
 main.addEventListener('input',e=>{if(e.target.id==='convertNumber')convert()});
 setInterval(()=>{if(!document.hidden){paintCard('world');paintCard('calendar');paintCard('water')}},30000);
}
function receiveBoard(m){
 if(!layout)return;
 switch(m.op){
 case 'desk':layout=m;if(!m.items.some(t=>t.id==='clipboard'))ui.clip='';refreshDesk();return;
 case 'feed':feed=m;break;
 case 'quotes':case 'tools':Object.assign(tools,m);break;
 case 'art':art[m.key]=m.url;break;
 case 'paste':ui.clip=m.text;break;
 }
 for(const b of boxes)paintCard(b.id)
}
function refreshDesk(){
 boxes=pack(layout.items,innerWidth,innerHeight);
 main.innerHTML=boxes.map(b=>`<article class="piece ${b.id} ${b.size}" data-id="${b.id}" style="left:${b.x}px;top:${b.y}px;width:${b.w}px;height:${b.h}px;border-radius:${b.radius}px">
 ${layout.locked?'':'<div class="grip" title="Arraste para mover"></div>'}<div class="face" style="zoom:${b.unit/178}"></div></article>`).join('');
 boxes.forEach(b=>paintCard(b.id));clipShapes()
}
function paintCard(id){
 const el=$('[data-id="'+id+'"] .face');if(!el||drag||el.querySelector('input:active,select:focus'))return;
 const b=boxes.find(b=>b.id===id);
 let html=renderWidget(b);
 if(el.lastHTML===html)return;
 const scroll=[...el.querySelectorAll('.roll')].map(a=>a.scrollTop);
 el.innerHTML=html;el.lastHTML=html;
 el.querySelectorAll('.roll').forEach((a,i)=>a.scrollTop=scroll[i]||0);
}
const command=(cmd,label,cls='',title='')=>`<button data-do="${esc(cmd)}" class="${cls}" title="${esc(title||label)}">${esc(label)}</button>`;
const sym=(cmd,code,title)=>`<button data-do="${esc(cmd)}" aria-label="${esc(title)}" title="${esc(title)}">${glyph(code)}</button>`;
const head=(text,extra='')=>`<header><strong>${esc(text)}</strong>${extra}</header>`;
const wrap=(s,cls='')=>`<div class="${cls}">${s}</div>`;
const row=(s)=>wrap(s,'row-flex');
const empty=(label,action='options',code='')=>`<button class="placeholder" data-do="${action}">${code?glyph(code):''}${esc(label)}</button>`;
const bar=(pct,color='')=>`<div class="meter"><div style="width:${Math.max(0,Math.min(pct,100))}%;background:${color}"></div></div>`;
const num=(n)=>Number(n).toLocaleString('pt-BR',{maximumFractionDigits:2});
const duration=n=>Math.floor(n/60)+':'+String(Math.floor(n%60)).padStart(2,'0');
const tabs=(id,names)=>wrap(names.map((n,i)=>command('tab:'+i,n,(ui[id]||0)===i?'on':'')).join(''),'segments');
function renderWidget({id,size}){
 const small=size==='P',large=size==='G',[title,,,g]=catalogWidgets[id];
 const now=new Date(),plus=action=>sym(action,'E710','Adicionar'),actions=layout.links?.[id]||[];
 const setup=sym('options','E712','Configurar');
 const fileRows=(list,doIt)=>wrap((list||[]).map((f,i)=>command(doIt+':'+(f.index??i),f.name,'one')).join(''),'roll');
 switch(id){
 case 'calendar':{
  const date=now.getDate(),first=new Date(now.getFullYear(),now.getMonth(),1).getDay(),n=new Date(now.getFullYear(),now.getMonth()+1,0).getDate();
  const events=feed.events||[],month=now.toLocaleDateString('pt-BR',{month:'long'});
  const panel=`<div class="dates"><b>${month}</b><div>${[...'DSTQQSS'].map(x=>'<em>'+x+'</em>').join('')}${'<i></i>'.repeat(first)}${Array.from({length:n},(_,i)=>`<span class="${date===i+1?'today':''}">${i+1}</span>`).join('')}</div></div>`;
  return wrap(wrap(head(now.toLocaleDateString('pt-BR',{weekday:'long'}),plus('native:calendar'))+`<div class="big">${date}</div>`+(events.map(e=>command('native:calendar',e,'event')).join('')||command('native:calendar','Sem eventos próximos','muted')),'today-box')+(small?'':panel),'month-grid')
 }
 case 'headphones':case 'battery':{
  const headphones=id==='headphones',v=headphones?feed.devices?.find(d=>d.headset):feed.battery;
  const level=headphones?v?.percent:v?.level;
  return `<button class="energy" data-do="native:battery"><span class="ring" style="--pct:${level??0}%;--tone:${level<20?'#ff766d':'#56db8d'}">${glyph(g)}</span>
  <b>${level!=null?level+'%':v?'Conectado':''}</b><span>${esc(headphones?v?.name||'Sem fone Bluetooth':v?v.ac?'Na tomada':'Na bateria':'Sem bateria')}</span></button>`
 }
 case 'market':{
  const market=tools.prices;
  return head(small?'Bolsa':'Bolsa e moedas',`<small>${esc(market?.at||'')}</small>`+setup)+wrap(watchlist().map(t=>{
   const item=market?.rows?.find(r=>r.ticker===t);
   const points=(item?.values||[]).map(Number).filter(Number.isFinite),lo=Math.min(...points),hi=Math.max(...points);
   const color=+item?.change<0?'#fe7876':'#5bdb8f';
   const graph=points.length>1?`<svg viewBox="0 0 108 26"><polyline fill="none" stroke="${color}" stroke-width="1.7" points="${points.map((v,i)=>i*108/(points.length-1)+','+(24-22*(v-lo)/(hi-lo||1))).join(' ')}"/></svg>`:'<span></span>';
   return `<div class="stock"><b>${esc(t.replace('-','/'))}</b>${small?'':graph}<div>${item?.price?num(item.price):market?item?.missingKey?'Requer chave':'Indisponível':'…'}${item?.price?`<small style="color:${color}">${num(item.change)}%</small>`:''}</div></div>`
  }).join('')||empty('Escolher ativos'),'roll')
 }
 case 'notes':return head('Notas',sym('native:note','E70F','Editar nota'))+command('native:note',feed.note||'Escrever uma nota…','note-text')+wrap(esc(now.toLocaleDateString('pt-BR',{day:'numeric',month:'short'})),'muted');
 case 'tasks':case 'kanban':{
  const all=(feed.tasks||[]).map((t,i)=>({...t,i})),pending=all.filter(t=>t.stage!=='Done');
  if(id==='tasks')return head('Tarefas',`<b>${pending.length}</b>`+plus('native:tasks'))+wrap(pending.map(t=>command('done:'+t.i,'○  '+t.text,'one')).join('')||empty('Nenhuma tarefa','native:tasks'),'roll');
  const names=['A fazer','Aguardando','Concluído'];
  return (small?tabs(id,['Fazer','Espera','Feito']):'')+wrap(['Todo','Waiting','Done'].map((stage,k)=>{
   if(small&&k!==(ui.kanban||0))return '';
   const group=all.filter(t=>t.stage===stage);
   return `<div class="lane" style="--tone:${['#50a8ff','#ffc155','#55d496'][k]}">${head(names[k],command('native:tasks',String(group.length)+' +'))}
   <div class="roll">${group.map(t=>command('stage:'+t.i,t.text,'task-line',t.text+' · Avançar etapa')).join('')}</div></div>`
  }).join(''),'lanes')
 }
 case 'usage':{
  const week=ui.usage===1,values=tools.usage?.[week?'week':'day']||[],total=values.reduce((x,y)=>x+y,0);
  return head(week?'Semana':'Hoje',tabs(id,['Dia','Semana']))+wrap((total>=3600?Math.floor(total/3600)+' h ':'')+Math.floor(total%3600/60)+' min','big')+
   wrap(values.map(v=>`<span style="height:${Math.max(3,v*100/Math.max(1,...values))}%"></span>`).join(''),'bars')+row(week?'Últimos 7 dias':'0h<span>6h</span><span>12h</span>18h')
 }
 case 'music':case 'media':{
  const t=feed.track,hub=id==='media';
  const image=art.cover&&t?`<img alt="" src="${art.cover}">`:glyph('E8D6');
  const info=`<b>${esc(t?.title||'Sem reprodução')}</b><small>${esc(t?.artist||'Mídia do Windows')}</small>`;
  const seek=`<input id="seek-${id}" class="seek" type="range" min="0" max="1000" value="${t?.length?Math.round(t.pos*1000/t.length):0}" data-source="${esc(t?.source)}" aria-label="Posição da faixa" ${t?.seekable?'':'disabled'}>${row(duration(t?.pos||0)+'<span>−'+duration((t?.length||0)-(t?.pos||0))+'</span>')}`;
  const controls=wrap([['previous','E892','Anterior'],['play',t?.playing?'E769':'E768',t?.playing?'Pausar':'Reproduzir'],['next','E893','Próxima']].map(([k,code,label],i)=>{
   const b=sym('media:'+k,code,label);return !t||t.buttons?.[i]===false?b.replace('<button','<button disabled'):b
  }).join(''),'transport');
  if(!hub)return wrap((small?'':wrap(image,'cover'))+wrap(info+seek+controls,'track'),'player');
  const groups=['Música','Podcasts','TV'];
  const links=actions.map((a,index)=>({...a,index})).filter(a=>a.group===groups[ui.media||0]);
  return wrap((small?'':wrap(wrap(image,'thumb')+info+controls,'track'))+wrap(tabs(id,groups)+(links.length?wrap(links.map(l=>`<button data-do="launch:${l.index}" title="${esc(l.name)}">${art[l.cover]?`<img src="${art[l.cover]}" alt="">`:glyph(g)}<span>${esc(l.name)}</span></button>`).join(''),'stations-grid roll'):empty('Adicionar à central','options','E710')),'stations'),'player')
 }
 case 'photos':return art.photo?`<img class="album" alt="" src="${art.photo}"><div class="photo-strip">${command('native:photos','Fotos')+sym('slide','E76C','Próxima foto')}</div>`:empty('Selecionar álbum','native:photos',g);
 case 'games':{
  const groups=['Triple A','Indies','Jogados'];
  const k=ui.games||0;
  let list=actions.map((a,index)=>({...a,index})).filter(a=>k===2?a.played:a.group===groups[k]);
  if(k===2)list.sort((a,b)=>b.played-a.played);
  const game=list[(ui.gameIndex||0)%list.length];
  return (art[game?.cover]?`<img class="game-back" src="${art[game.cover]}" alt="">`:'')+tabs(id,small?['AAA','Indie','Recentes']:groups)+(game?wrap(`<strong>${esc(game.name)}</strong>${game.details&&!small?`<small>${esc(game.details)}</small>`:''}`+row(sym('cycle','E76C','Próximo jogo')+(game.score?`<b class="score">${esc(game.score)}</b>`:'')+command('launch:'+game.index,'Jogar','play-game')+setup),'game-now'):empty(k===2?'Sem jogos recentes':'Adicionar jogo','options',g))
 }
 case 'world':return wrap(cities().slice(0,small?2:4).map(zone=>{
  const time=new Intl.DateTimeFormat('pt-BR',{timeZone:zone,hour:'2-digit',minute:'2-digit',hourCycle:'h23'}).format(now);
  const [h,m]=time.split(':').map(Number);
  const localDay=z=>Date.parse(new Intl.DateTimeFormat('sv-SE',{timeZone:z}).format(now));
  const offset=Math.round((localDay(zone)-localDay())/86400000);
  const diff=h-now.getHours()+offset*24;
  const relative=(offset===0?'Hoje':offset<0?'Ontem':'Amanhã')+(diff?' '+(diff>0?'+':'')+diff+'h':'');
  return `<button class="city" data-do="options"><div class="city-dial ${h<6||h>=18?'night':''}"><em style="transform:rotate(${h*30+m/2}deg)"></em><em style="transform:rotate(${m*6}deg)"></em></div><b>${zones[zone]}</b><small>${time}</small><small>${relative}</small></button>`
 }).join(''),'cities');
 case 'weather':{
  const f=feed.forecast;if(!f)return empty(feed.city?'Previsão indisponível · '+feed.city:'Escolher cidade','native:weather',g);
  const [temp,desc]=f.now.split(' · ');
  const sky=n=>{
   const sun='<circle cx="9" cy="9" r="5" fill="#ffda68" stroke="#ffda68"/><path stroke="#ffda68" d="M9 0v2M9 16v2M0 9h2M16 9h2M3 3l1 1M14 14l1 1M15 3l-1 1M4 14l-1 1"/>';
   const cloud='<path fill="#f6f9ff" d="M6 17a4 4 0 1 1 1-8A6 6 0 0 1 19 10a3.5 3.5 0 0 1 0 7Z"/>';
   const rain='<path stroke="#b2e7ff" d="M8 19l-1 3M13 19l-1 3M18 19l-1 3"/>';
   const thunder='<path fill="#ffd962" stroke="#ffd962" d="M11 15h5l-4 4h3l-5 4 2-5h-2Z"/>';
   return `<svg viewBox="0 0 24 24" width="22" height="22" stroke-linecap="round" stroke-width="1.6">${n<3?sun:''}${n?cloud:''}${n>=95?thunder:n>=51?rain:''}</svg>`
  };
  const hourly=['Agora '+temp.split(' ')[0]+'°',...f.hours].map((s,i)=>{
   const [hour,deg]=s.split(' ');return wrap(esc(hour)+sky(f.codes?.[i]??3)+esc(deg))
  }).join('');
  return head(feed.city,`<button data-do="native:weather" title="Previsão">${sky(f.codes?.[0]??3)}</button>`)+row(wrap(esc(temp),'big')+esc(desc))+(!small?wrap(hourly,'hours'):'')+(large?wrap(f.days.map(d=>wrap(esc(d))).join(''),'roll'):'')
 }
 case 'performance':return head(title)+['cpu','ram'].map(k=>row(k.toUpperCase()+'<b>'+(feed[k]??'–')+'%</b>')+bar(feed[k]||0)).join('');
 case 'storage':return head('Disco '+(tools.disk?.name||''))+(tools.disk?wrap(num(tools.disk.free/1073741824)+' GB livres','big')+bar(100*(1-tools.disk.free/tools.disk.total)):'');
 case 'network':return head(title)+wrap(tools.net?.map(n=>row(esc(n.name)+'<span>'+num(n.speed/1000000)+' Mb/s</span>')).join('')||'Sem conexão','roll');
 case 'devices':return head(title,setup)+wrap(feed.devices?.map(v=>row(esc(v.name)+'<b>'+(v.percent!=null?(v.cached?'~':'')+v.percent+'%':v.usb?'USB':'Bluetooth')+'</b>')).join('')||'Sem acessórios','roll');
 case 'reading':return head(title,sym('library','E736','Biblioteca'))+(layout.reading.length?fileRows(layout.reading,'read'):empty('Abrir Biblioteca','library'));
 case 'shortcuts':case 'mail':return head(title,setup)+(id==='mail'?command('mail','Nova mensagem','one'):'')+(actions.length?fileRows(actions,'launch'):empty(id==='mail'?'Adicionar webmail':'Adicionar atalho'));
 case 'downloads':case 'recent':return head(title)+fileRows(tools[id]||[],'file')+(!tools[id]?.length?wrap('Nenhum documento','muted'):'');
 case 'water':{
  const count=layout.water?.day===now.toDateString()?layout.water.count:0;
  return head(title)+wrap(count+' / 8','big')+bar(count*12.5,'#6ccaff')+row(command('drink:-1','−')+command('drink:1','+ 1 copo'))
 }
 case 'converter':return head(title)+row('<input aria-label="Valor" id="convertNumber" type="number" value="1"><select aria-label="Conversão" id="convertUnit"><option>km → mi</option><option>kg → lb</option><option>°C → °F</option></select>')+'<b id="result">0,62</b>';
 case 'clipboard':return head('Texto',command('paste','Ler'))+wrap(esc(ui.clip||'Toque em Ler para exibir.'),'roll')+(ui.clip?command('clear','Ocultar'):'');
 }
}
function convert(){
 const n=+$('#convertNumber').value;
 $('#result').textContent=num([n/1.609344,n/.45359237,n*1.8+32][$('#convertUnit').selectedIndex])
}
function boardAction(cmd,id){
 const [op,arg]=cmd.split(':'),n=+arg;
 switch(op){
 case 'tab':ui[id]=n;ui.gameIndex=0;paintCard(id);break;
 case 'cycle':ui.gameIndex=(ui.gameIndex||0)+1;paintCard(id);break;
 case 'native':send('native',{action:arg});break;
 case 'media':send('gallery',{action:arg});break;
 case 'stage':case 'done':send('gallery',{action:'task',index:n,...feed.tasks[n],target:op==='done'?'Done':null});break;
 case 'slide':send('gallery',{action:'slide'});break;
 case 'options':send('app',{page:'widgets'});send('desk-change',{id,action:'edit'});break;
 case 'launch':send('run-link',{id,index:n});break;
 case 'library':send('app',{page:'library'});break;
 case 'file':send('open-file',{index:n});break;
 case 'read':send('visit',{url:layout.reading[n].path});break;
 case 'mail':case 'paste':send(op);break;
 case 'clear':ui.clip='';paintCard(id);break;
 case 'drink':{
  const day=new Date().toDateString(),v=layout.water?.day===day?layout.water.count:0;
  send('desk-change',{action:'water',water:{day,count:Math.max(0,Math.min(99,v+n))}});break
 }
 }
}
function testGallery(){
 try{
  const original=db.desk;
  db.desk={items:[],links:{}};
  preset();preset();
  if(desk().items.length!==14||new Set(desk().items.map(t=>t.id)).size!==14)throw Error('presets');
  for(const [w,h] of [[1366,700],[1920,1010],[1080,1770],[970,530]]){
   const a=pack(desk().items,w,h);
   if(a.length!==14||a.some((r,i)=>r.x<0||r.y<0||r.x+r.w>w||r.y+r.h>h||a.slice(i+1).some(s=>s.x<r.x+r.w&&s.x+s.w>r.x&&s.y<r.y+r.h&&s.y+s.h>r.y)))throw Error('Layout '+w);
  }
  layout={...desk(),reading:[]};
  for(const id in catalogWidgets)for(const size of ['P','M','G'])if(!renderWidget({id,size}))throw Error(id);
  layout=null;draw('widgets');if(document.querySelectorAll('.choice').length!==Object.keys(catalogWidgets).length)throw Error('Galeria');
  applyDesk();db.desk=original;return true
 }catch(e){return e.stack}
}
// Executed only by the disposable Studio smoke test.
function testBoard(){
 try{
  if(boxes.length!==14||main.querySelectorAll('.piece').length!==14)throw Error('14 cartões');
  receiveBoard({op:'feed',events:['18/12  10:30  Revisão de projeto','19/12  08:00  Planejamento'],note:'Retomar a leitura e revisar os destaques da semana.',
   tasks:[{text:'Finalizar o relatório',stage:'Todo'},{text:'Organizar leituras',stage:'Todo'},{text:'Reunião do projeto',stage:'Waiting'},{text:'Revisar notas',stage:'Done'}],
   devices:[{name:'Fone Bluetooth',percent:82,headset:true}],battery:{level:77,ac:true},city:'São Paulo',
   forecast:{now:'26 °C · Nuvens',hours:['14h 26°','15h 24°','16h 24°','17h 22°','18h 21°'],codes:[1,0,2,3,63,95],days:['18/12  18–27 °C']},
   track:{artist:'Artista de exemplo',title:'Horizonte',playing:true,length:276,pos:120,source:'123',seekable:true,buttons:[true,true,true]}});
  receiveBoard({op:'tools',usage:{day:[0,0,0,0,0,0,0,240,520,1150,810,1400,120,430,120,540,0,0,0,0,0,0,0,0],week:[5580,2224,3385,4580,5600,1720,1800]}});
  if(!$('.tasks .one')||$('.tasks .roll').children.length!==3||$('.kanban .lanes').children.length!==3||!$('.music .seek')||$('.world .cities').children.length!==4)throw Error('dados '+['.tasks .one','.kanban .lane','.music .seek','.world .city'].map(x=>main.querySelectorAll(x).length)+' '+main.innerText.slice(0,450));
  for(const node of main.querySelectorAll('.piece')){
   const b=node.getBoundingClientRect();
   if(b.right>innerWidth+1||b.bottom>innerHeight+1||document.elementFromPoint(b.left+5,b.top+b.height/2)?.closest('article')!==node)throw Error('posição '+node.dataset.id);
  }
  boardAction('tab:1','usage');
  if($('.usage .bars').children.length!==7)throw Error('resumo da semana');
  boardAction('tab:0','usage');return true
 }catch(e){return e.message}
}
