const levels = ['Leve','Equilibrado','Intenso'];
const lightPreference=matchMedia('(prefers-color-scheme: light)');
function focusTheme(){
 const mode=(inCatalog()?db.catalog?.theme:p().focusTheme)||'dark';
 document.body.classList.toggle('light-focus',!mini&&['study','library','drafts'].includes(tab)&&(mode==='light'||(mode==='system'&&lightPreference.matches)));
}
lightPreference.addEventListener('change',focusTheme);
const effects = [
 'A ilha mantém todos os avisos que você ativou.',
 'A ilha silencia notificações de aplicativos.',
 'A ilha também silencia agenda, clima, conexões e desempenho.'
];
const focusIcons = {
 play:'M8 5v14l11-7z', pause:'M8 5v14M16 5v14', stop:'M6 6h12v12H6z',
 clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
 music:'M9 17V6l11-2v11M9 10l11-2M9 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0M20 15a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
 chat:'M20 11a8 8 0 0 1-11 7.5L4 20l1.4-5A8 8 0 1 1 20 11ZM9 10h6M9 13h4',
 book:'M3 5q5-2 9 1 4-3 9-1v14q-5-2-9 1-4-3-9-1zM12 6v14',
 apps:'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
 windows:'M4 4h16v16H4zM12 4v16M4 12h16',
 settings:'M3 7h4m4 0h10M3 17h10m4 0h4M7 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M13 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0',
 notes:'M14 4H5v16h14v-9M10 14l.5-3L19 2.5l2.5 2.5-8.5 8.5z',
 coffee:'M4 9h13v5a6 6 0 0 1-6 6h-1a6 6 0 0 1-6-6zM17 10h1a3 3 0 1 1 0 6h-1M8 3v2m5-2v2',
};
function icon(name){
 return `<svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="${focusIcons[name]}"/></svg>`;
}
function actionButton(action,label,symbol,classes=''){
 return `<button data-a="${esc(action)}" class="focus-button ${classes}" aria-label="${esc(label)}" title="${esc(label)}">${icon(symbol)}<span>${esc(label)}</span></button>`;
}
function focusControls(){
 if(timer.time){
  return actionButton(timer.paused?'resume':'hold',timer.paused?'Retomar':'Pausar',timer.paused?'play':'pause','primary')
   + btn('add','+5 min') + actionButton('stop','Encerrar','stop','end');
 }
 const start=actionButton('start','Iniciar foco','play',timer.suggestRest?'':'primary');
 const rest=actionButton('rest',`Intervalo · ${mini?timer.rest||5:p().rest} min`,'coffee',timer.suggestRest?'primary':'');
 return timer.suggestRest?rest+start:start+rest;
}
function segment(key,values){
 return values.map((v,i)=>`<button data-a="${key}:${key==='level'?i:v}" aria-pressed="false">${esc(v)}${key==='minutes'?' min':''}</button>`).join('');
}
function studyScreen(a){
 return `<div class="focus-space">
 <section class="focus-hero">
  <div class="session">
   <div class="dial">
    <svg viewBox="0 0 220 220" aria-hidden="true"><circle cx="110" cy="110" r="103"/><circle id="arc" cx="110" cy="110" r="103" pathLength="100"/></svg>
    <div role="status" id="status"></div><div id="time" role="timer"></div><div id="finish"></div>
   </div>
   <div class="session-controls" id="controls"></div>
  </div>
  <div class="session-settings">
   <label for="task">Objetivo da sessão</label>
   <input id="task" maxlength="200" placeholder="O que você quer concluir?" value="${esc(a.task)}">
   <div id="duration">
    <label for="focus">Duração do foco</label>
    <div role="group" aria-label="Duração em minutos" class="segment">
     ${segment('minutes',[15,25,50])}
     <label class="custom-time"><input type="number" aria-label="Duração personalizada em minutos" min="1" max="180" placeholder="Outra" id="focus" value="${[15,25,50].includes(a.focus)?'':a.focus}"><span> min</span></label>
    </div>
   </div>
   <label id="levelLabel">Nível de foco</label>
   <div role="group" aria-labelledby="levelLabel" class="segment">${segment('level',levels)}</div>
   <div class="hint" id="effect" aria-live="polite"></div>
   <div class="system-focus">${actionButton('notifications','Não incomodar no Windows','windows','link')}<small id="system-state"></small></div>
  </div>
 </section>
 <div class="daily"><div>${icon('clock')}<span id="today"></span></div>${actionButton('pin-focus','Fixar widget','apps','link')}</div>
 <nav class="shortcuts" aria-label="Atalhos de estudo">
  ${actionButton('spotify','Spotify','music')}${actionButton('chat','ChatGPT','chat')}
  ${actionButton('nav:library','Biblioteca','book')}${actionButton('nav:apps','Aplicativos','apps')}
  ${(a.apps||[]).slice(0,3).map((app,i)=>actionButton('open-app:'+i,app.name,'apps','user-app')).join('')}
 </nav>
 <details><summary>${icon('notes')}Onde parei<span id="last-note">${esc(a.note)}</span></summary>
  <textarea id="note" aria-label="Onde parei" maxlength="1000" rows="3" placeholder="Deixe uma pista para a próxima sessão…">${esc(a.note)}</textarea>
  <div class="row"><small>Salvo automaticamente neste perfil.</small>${btn('page','Criar página no NoteCraft')}</div>
 </details>
 <details id="preferences"><summary>${icon('settings')}Preferências do perfil</summary>
  <div class="preference-line">
   <label>Intervalo (min)<input id="rest" type="number" min="1" max="60" value="${a.rest}"></label>
   ${field('playlist','Playlist do Spotify',a.playlist,'url',2048)}
   ${select('focusTheme','Tema do painel',{dark:'Escuro',light:'Claro',system:'Seguir o Windows'},a.focusTheme||'dark')}
   ${btn('prefs','Salvar','primary')}
  </div>
  <small>O nível pode mudar durante o foco. Ao pausar ou iniciar o intervalo, a ilha volta a mostrar os avisos. O Não incomodar é controlado pelo Windows.</small>
 </details>
 <details><summary>${icon('book')}Perfis de estudo</summary>
  ${field('newName','Nome da matéria ou curso','','text',55)}
  <div class="row">${btn('new','Criar perfil','primary')}${btn('rename','Renomear atual')}</div>
 </details></div>`;
}
function focusTile(){
 return `<div class="focus-tile">
  <div class="tile-heading"><small id="status"></small>${actionButton('quick:study','Ajustar foco','settings')}</div>
  <div class="tile-clock"><div id="time" role="timer"></div>
   <select aria-label="Nível de foco" id="tile-level">${opt(levels,'1')}</select>
  </div>
  <progress id="progress" max="100" value="100" aria-label="Tempo restante"></progress>
  <div id="controls" class="session-controls"></div>
  <div id="tile-task"></div>
  <nav class="tile-shortcuts">${actionButton('quick:spotify','Spotify','music')}${actionButton('quick:chat','ChatGPT','chat')}${actionButton('quick:library','Livros','book')}</nav>
 </div>`;
}
function clock(){
 const el=$('#time');
 if(!el)return;
 const a=p(), active=!!timer.time;
 const level=(mini?timer.level:a.level)??1;
 const minutes=(mini?timer.focus:a.focus)||25;
 el.textContent=timer.time||String(minutes).padStart(2,'0')+':00';
 const status=timer.paused&&timer.onBreak?'Intervalo pausado':timer.status||'Pronto para começar';
 const title=mini?(active||timer.suggestRest?status:timer.profile||'Foco'):(status==='Pronto para começar'?'Pronto':status);
 if($('#status').textContent!==title)$('#status').textContent=title;
 const seconds=active?timer.time.split(':').reduce((v,x)=>v*60+Number(x),0):minutes*60;
 const left=active&&timer.total?Math.min(100,seconds*100/timer.total):100;
 const box=$('#controls'),html=focusControls();
 if(box.dataset.last!==html){
  const hadFocus=box.contains(document.activeElement);
  box.innerHTML=html;
  box.dataset.last=html;
  if(hadFocus)box.querySelector('.primary').focus({preventScroll:true});
 }
 if(mini){
  $('#tile-level').value=String(level);
  $('#tile-level').disabled=!!timer.onBreak;
  $('#progress').value=left;
  $('#tile-task').textContent=timer.task||timer.profile||'';
  return;
 }
 $('#arc').style.strokeDashoffset=String(100-left);
 $('.dial').classList.toggle('paused',!!timer.paused);
 $('.dial').classList.toggle('resting',!!timer.onBreak);
 $('#finish').textContent=timer.paused?'Tempo restante':active?
   'Termina às '+new Date(Date.now()+seconds*1000).toLocaleTimeString('pt-BR',{hour:'2-digit',minute:'2-digit'}):levels[level];
 $('#duration').hidden=active;
 $('#profile').disabled=active;
 for(const b of document.querySelectorAll('.segment button')){
  const [key,v]=b.dataset.a.split(':');
  b.setAttribute('aria-pressed',String(+v===(key==='level'?level:minutes)));
  b.disabled=key==='level'&&!!timer.onBreak;
 }
 $('.custom-time').classList.toggle('chosen',![15,25,50].includes(minutes));
 const hint=timer.onBreak?'Durante o intervalo, os avisos da ilha voltam ao normal.':
  timer.paused?'Avisos liberados durante a pausa. Ao retomar, vale o nível selecionado.':effects[level];
 if($('#effect').textContent!==hint)$('#effect').textContent=hint;
 $('#system-state').textContent=timer.systemFocus?'Foco do Windows ativo':'';
 const count=timer.sessions||0;
 $('#today').textContent=`Hoje · ${count} ${count===1?'sessão concluída':'sessões concluídas'} · ${timer.minutes||0} min`;
 const pin=$('[data-a="pin-focus"]');
 pin.hidden=db.widgets.some(w=>w.type==='foco'&&allowed(w));
}
function focusOption(key,v){
 const a=p();
 if(key==='level'){
  if(!Number.isInteger(v)||v<0||v>2)return;
  a.level=v;
 }else{
  if(timer.time)return;
  if(!Number.isInteger(v)||v<1||v>180){
   if($('#focus'))$('#focus').value=[15,25,50].includes(a.focus)?'':a.focus;
   throw Error('Escolha uma duração de 1 a 180 minutos.');
  }
  a.focus=v;
  if($('#focus'))$('#focus').value=[15,25,50].includes(v)?'':v;
 }
 save();updateContext();clock();
}
function pinFocus(){
 if(focusCard())return;
 let widget=db.widgets.find(w=>w.type==='foco'&&(!w.profile||w.profile===p().id));
 if(!widget){
  widget={...spec({version:1,type:'foco',title:'Modo Foco',size:'Médio'}),id:uid()};
 }
 setPinned(widget,true);if(!db.widgets.includes(widget))db.widgets.push(widget);
 save();pins();clock();toast('Widget de foco fixado na área de trabalho.');
}
