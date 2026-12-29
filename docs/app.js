'use strict';
const $ = id => document.getElementById(id);
const play=$('play'), pin=$('pin'), note=$('note'), comment=$('comment');
const examples={ru:comment.value,en:'Move the button closer to the text'};
let lang='ru';
const state={point:[.256,.561],field:[.49,.46]};
function position() {
  const w=play.clientWidth,h=play.clientHeight;
  const clamp=(v,l,r)=>Math.max(l,Math.min(v,r));
  const x=clamp(state.point[0]*w,10,w-10), y=clamp(state.point[1]*h,10,h-10);
  const a=clamp(state.field[0]*w,4,w-note.offsetWidth-4);
  const b=clamp(state.field[1]*h,4,h-note.offsetHeight-4);
  pin.style.left=x+'px'; pin.style.top=y+'px';
  note.style.left=a+'px'; note.style.top=b+'px';
  for(const line of play.querySelectorAll('line')){
    line.setAttribute('x1',x);line.setAttribute('y1',y);
    line.setAttribute('x2',a+note.offsetWidth/2);line.setAttribute('y2',b+note.offsetHeight/2);
  }
}
function makeDraggable(button,element,key){
  let drag=null;
  function place(x,y){
    const w=play.clientWidth,h=play.clientHeight;
    const isPin=element===pin;
    const min=isPin?10:4;
    state[key]=[Math.max(min,Math.min(w-min-(isPin?0:element.offsetWidth),x))/w,
                Math.max(min,Math.min(h-min-(isPin?0:element.offsetHeight),y))/h];
    position();
  }
  button.onpointerdown=e=>{
    if(e.button!==0)return;
    drag=[e.clientX-element.offsetLeft,e.clientY-element.offsetTop];
    button.setPointerCapture(e.pointerId);
  };
  button.onpointermove=e=>{if(drag) place(e.clientX-drag[0],e.clientY-drag[1]);};
  button.onlostpointercapture=button.onpointercancel=button.onpointerup=()=>{drag=null;};
  button.onkeydown=e=>{
    const vector={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
    if(!vector)return;
    e.preventDefault();
    const n=e.shiftKey?12:3;
    place(element.offsetLeft+vector[0]*n,element.offsetTop+vector[1]*n);
  };
}
makeDraggable(pin,pin,'point'); makeDraggable($('handle'),note,'field');
$('reset-demo').onclick=()=>{
  state.point=[.256,.561];state.field=[.49,.46];
  comment.value=examples[lang];position();
};
new ResizeObserver(position).observe(play);
new ResizeObserver(position).observe(note);
position();
const feedback={
 ru:'Замечания к снимку 1200 × 774 px.\n\n1. [x=982, y=42 · 81.8%, 5.4%]\nУвеличь контраст кнопки на светлом фоне.\n\n2. [x=307, y=434 · 25.6%, 56.1%]\nСдвинь кнопку к описанию, оставь отступ 24 px.\n\n3. [x=1052, y=691 · 87.7%, 89.3%]\nУточни, входит ли гид в число участников.',
 en:'Feedback for a 1200 × 774 px screenshot.\n\n1. [x=982, y=42 · 81.8%, 5.4%]\nIncrease button contrast on the light background.\n\n2. [x=307, y=434 · 25.6%, 56.1%]\nMove the button closer to the text. Leave a 24 px gap.\n\n3. [x=1052, y=691 · 87.7%, 89.3%]\nDoes the group size include the guide?'
};
$('feedback').textContent=feedback.ru;
const buttons=document.querySelectorAll('[data-mode]');
for(const btn of buttons)btn.onclick=()=>{
  const mode=btn.dataset.mode;
  for(const b of buttons)b.setAttribute('aria-pressed',b===btn);
  document.querySelectorAll('[data-step]').forEach(el=>el.hidden=el.dataset.step!==mode);
  $('product').hidden=mode==='text';
  $('feedback').hidden=mode!=='text';
  if(mode!=='text') $('product').src=mode==='edit'?'editor.png':'feedback.png';
};
const labels=document.querySelectorAll('[data-en]');
for(const el of labels)el.dataset.ru=el.textContent;
function language(next) {
  if(comment.value===examples[lang])comment.value=examples[next];
  lang=next; document.documentElement.lang=lang;
  for(const el of labels)el.textContent=el.dataset[lang];
  $('feedback').textContent=feedback[lang];
  $('language').textContent=lang==='ru'?'EN':'RU';
  $('language').setAttribute('aria-label',lang==='ru'?'Switch to English':'Переключить на русский');
  document.title=lang==='ru'?'Pinshot — снимки экрана с комментариями':'Pinshot — screenshots with draggable comments';
  position();
}
$('language').onclick=()=>{
  language(lang==='ru'?'en':'ru');
  const u=new URL(location.href);u.searchParams.set('lang',lang);
  history.replaceState(null,'',u);
};
if(new URLSearchParams(location.search).get('lang')==='en')language('en');
