import { useLayoutEffect, useRef } from 'react';
import './graphs.css';
import {Steps} from './Steps';
import {Generic} from './Generic';

const clamp = (v, min = 0, max = 1) => Math.max(min, Math.min(v, max));
const waves = ['Sine','Triangle','Sawtooth','Square'];
const sign = n => (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n);
const unit = (n, label) => <>{n}<small> {label}</small></>;
const time = t => t>=1?t+' s':+(t*1000).toPrecision(4)+' ms';
const db = n => unit(sign(n), 'dB');
const cx = (e) => {
  const r=e.currentTarget.getBoundingClientRect();
  return [clamp((e.clientX-r.left)/r.width),clamp((e.clientY-r.top)/r.height)];
};

// Use pointer capture so the parameter remains under control across a window edge.
function move(update) {
  return {
    onPointerDown(e) {
      if (e.button || !e.isPrimary) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      update(e,true);
    },
    onPointerMove(e) {
      if(e.currentTarget.hasPointerCapture(e.pointerId)) update(e,false);
    }
  };
}
function keys(name,value,min,max,increment,apply,display=value) {
  return {tabIndex:0,role:'slider','aria-label':name,'aria-valuemin':min,'aria-valuemax':max,
    'aria-valuenow':value,'aria-valuetext':String(display),
    onKeyDown(e) {
      const next = {Home:min,End:max,ArrowLeft:value-increment,ArrowDown:value-increment,
        ArrowRight:value+increment,ArrowUp:value+increment,PageUp:value+10*increment,PageDown:value-10*increment};
      if (!Object.hasOwn(next,e.key)) return;
      e.stopPropagation();
      e.preventDefault();
      apply(clamp(+next[e.key].toFixed(4),min,max));
    }};
}

function Plot({info:{ink,paper,scale},w,h,draw,deps}) {
  const ref = useRef(null);
  const density=clamp(Math.ceil(scale * window.devicePixelRatio),2,4);
  useLayoutEffect(() => {
    const c=ref.current.getContext('2d');
    c.setTransform(density,0,0,density,0,0);
    c.clearRect(0,0,w,h);
    c.fillStyle=c.strokeStyle=ink;
    c.lineWidth=3.5;
    c.lineJoin='round';
    draw(c,ink,paper);
  },[density,ink,paper,...deps]);
  return <canvas aria-hidden="true" ref={ref} width={w*density} height={h*density} style={{width:w,height:h}}/>;
}
function line(c,pts) {
  c.beginPath(); for (const [x,y] of pts) c.lineTo(x,y); c.stroke();
}
function dot(c,x,y,r,stroke=false) {
  c.beginPath(); c.arc(x,y,r,0,2*Math.PI); c.fill(); if(stroke)c.stroke();
}

function sample(wave,phase) {
  switch(wave) {
    case 0:return Math.sin(phase*Math.PI*2);
    case 1:return 1-4*Math.abs(phase-.5);
    case 2:return 2*phase-1;
    default:return phase<.5?1:-1;
  }
}

function Oscillator({info}) {
  const {node:{params:{waveform:wave,frequency:freq,amplitude:amp}},change}=info;
  function draw(c) {
    const count=clamp((wave===2?3:2)*freq/55,.25,18);
    const pts=[];
    for(let i=0;i<=600;i++){
      const phase=(i*count/600)%1;
      const v=sample(wave,phase);
      pts.push([23+200*i/600,56-v*amp*41]);
    }
    line(c,pts);
  }
  return <>
    <Plot info={info} w={246} h={100} draw={draw} deps={[wave,amp,freq]}/>
    <select className="pg-wave" aria-label="Waveform" title={waves[wave]+' (click to change waveform)'} value={wave} onChange={e=>change({waveform:+e.target.value})}>
      {waves.map((text,v)=><option value={v} key={v}>{text}</option>)}
    </select>
    <label className="pg-freq">
      <input type="number" min="20" max="20000" step="any" key={freq} defaultValue={freq} aria-label="Oscillator frequency (Hz)"
        title="Click to enter a frequency" style={{width:clamp(String(freq).length,2,10)*.59+'em'}}
        onFocus={e=>e.target.select()}
        onKeyDown={e=>{
          e.stopPropagation();
          if(e.key==='Escape')e.target.value=String(freq);
          if(e.key==='Enter'||e.key==='Escape')e.target.blur();
        }}
        onBlur={e=>{
          const value=e.target.value===''?freq:clamp(+e.target.value,20,20000);
          e.target.value=String(value);
          if(value!==freq)change({frequency:value});
        }}/> <small>Hz</small>
    </label>
  </>;
}

function Modulator({info}) {
  const clock=info.node.kind==='clock';
  const {rate,width,waveform,depth,offset}=info.node.params;
  function draw(c) {
    // Show the pulse width or LFO excursion. Keep zero in view for offset waves.
    const cycles=clamp(rate,.5,10);
    const limit=clock?1:Math.max(1,depth+Math.abs(offset));
    const points=[];
    for(let i=0;i<=1000;i++){
      const phase=(i*cycles/1000)%1;
      const value=clock?(phase<width?1:-1):(sample(waveform,phase)*depth+offset)/limit;
      points.push([20+248*i/1000,22-11*value]);
    }
    c.lineWidth=2.5;
    line(c,points);
  }
  return <Generic info={info}>
    <Plot info={info} w={288} h={40} draw={draw} deps={[rate,width,waveform,depth,offset]}/>
  </Generic>;
}

const cutoffAt=t=>+(20*1000**t).toPrecision(4);
const logCutoff=f=>Math.log10(f/20)/3;
// Stretch the bass register so the first two octaves remain readable.
// The curve, labels and pointer share this same invertible axis.
const warp=f=>Math.asinh(Math.log(f/180));
const low=warp(20), span=warp(20000)-low;
const pixelAt=f=>30+420*(warp(f)-low)/span;
const frequencyAt=x=>180*Math.exp(Math.sinh(low+span*clamp((x-30)/420)));
function Filter({info}) {
  const {node:{params:{resonance:q,cutoff,mode}},change}=info;
  const start=useRef(null);
  function draw(c,ink,paper) {
    // Unmodulated state-variable filter response at 48 kHz.
    const w0=Math.tan(Math.PI*cutoff/48000);
    function point(f){
      const u=Math.tan(Math.PI*f/48000)/w0;
      const numerator=mode===1?u*u:mode===2?u:1;
      const gain=20*Math.log10(numerator/Math.hypot(1-u*u,u*(2-1.95*q)));
      return 65-(gain<0?128*Math.tanh(gain/22):1.94*gain);
    }
    const curve=Array.from({length:471},(_,x)=>[x,point(frequencyAt(x))]);
    c.fillRect(0,0,470,217);
    c.strokeStyle=c.fillStyle=paper;
    for(let x=4;x<470;x+=8){
      for(let y=214;y>=curve[x][1]+6;y-=8)dot(c,x,y,1.1+1.18*y/217);
    }
    line(c,curve);
    const x=pixelAt(cutoff),y=point(cutoff);
    c.lineWidth=2; line(c,[[x,y],[x,217]]);
    c.lineWidth=3; c.fillStyle=ink; dot(c,x,y,9,true);
    c.strokeStyle=ink; c.lineWidth=1.7;
    line(c,[[22,229],[458,229]]);
    const ticks=[20,100,1000,10000].map(pixelAt);
    for(const tx of [...ticks,x])line(c,[[tx,224],[tx,237]]);
  }
  const setAxis=e=>{
    const [x]=cx(e);
    change({cutoff:+frequencyAt(470*x).toPrecision(4),resonance:+clamp(start.current.q+(start.current.y-e.clientY)/start.current.height).toFixed(3)});
  };
  const x=pixelAt(cutoff);
  return <>
    <div className="pg-response" title="Drag left or right for cutoff, up or down for resonance"
      {...move((e,first)=>{
        if(first)start.current={q,y:e.clientY,height:e.currentTarget.getBoundingClientRect().height};
        setAxis(e);
      })}>
      <Plot info={info} w={470} h={240} draw={draw} deps={[q,cutoff,mode]}/>
      {[20,100,1000,10000].map(f=>Math.abs(pixelAt(f)-clamp(x,56,411))>66&&<span key={f} style={{left:pixelAt(f)}}>{f>=1000?f/1000+'k':f}</span>)}
      <strong style={{left:clamp(x,56,411)}}>{unit(cutoff,'Hz')}</strong>
    </div>
    <div className="pg-sliders">
      <label>{unit(cutoff,'Hz')}
        <input type="range" aria-label="Cutoff frequency" aria-valuetext={cutoff+' Hz'} min="0" max="1" step="0.0001" value={logCutoff(cutoff)}
          onChange={e=>change({cutoff:cutoffAt(+e.target.value)})}
          onKeyDown={e=>{
            if(e.key.startsWith('Arrow')){
              e.preventDefault();e.stopPropagation();
              const sign=['ArrowRight','ArrowUp'].includes(e.key)?1:-1;
              change({cutoff:clamp(cutoff+sign*(e.shiftKey?10:1),20,20000)});
            }
          }}/>
      </label>
      <label>Q {q.toFixed(2)}
        <input type="range" aria-label="Resonance (Q)" min="0" max="1" step="0.01" value={q} onChange={e=>change({resonance:+e.target.value})}/>
      </label>
    </div>
  </>;
}

function Envelope({info}) {
  const {node:{params:{attack:a,decay:d,sustain:s,release:r}},change}=info;
  const start=useRef(null);
  const norm=t=>Math.log10(t*1000)/4;
  const xa=60+49*norm(a),xd=119+54*norm(d),xr=251+65*norm(r);
  const ys=70-56*s;
  const sections=[
    ['attack','Attack',a,xa,14,49],['decay','Decay',d,xd,ys,54],
    ['sustain','Sustain',s,231,ys,56],['release','Release',r,xr,70,65]
  ];
  function draw(c,ink,paper){
    const points=[[22,70],...sections.map(([, , ,x,y])=>[x,y])];
    line(c,points); c.lineWidth=3;c.fillStyle=paper;
    points.forEach(([x,y])=>dot(c,x,y,5.5,true));
  }
  return <>
    <Plot info={info} w={330} h={110} draw={draw} deps={[a,d,s,r]}/>
    {sections.map(([name,label,v,x,y,size],i)=>{
      const vertical=name==='sustain';
      const value=vertical?Math.round(100*v)+'%':time(v);
      const apply=n=>change({[name]:n});
      const adjust=(e,first)=>{
        if(first) {
          start.current={v,x:e.clientX,y:e.clientY,scale:e.currentTarget.getBoundingClientRect().width/26};
          return;
        }
        const p=start.current;
        const delta=(vertical?p.y-e.clientY:e.clientX-p.x)/(p.scale*size);
        apply(vertical?+clamp(p.v+delta).toFixed(2):+(0.001*10000**clamp(norm(p.v)+delta)).toPrecision(4));
      };
      return <div key={name}>
        <div className="pg-env-handle" style={{left:x-13,top:y-13,cursor:vertical?'ns-resize':'ew-resize'}}
          {...keys(label,v,vertical?0:.001,vertical?1:10,vertical?.01:.001,apply,value)} {...move(adjust)}
          title={label+' '+value+' (drag '+(vertical?'up or down':'left or right')+')'}>
          <span>{value}</span>
        </div>
        <div className="pg-env-label" style={{left:32+i*87}}>{label[0]}</div>
      </div>;
    })}
  </>;
}

function Decibels({info}) {
  const {node,change,playing,level,peaks=[level,level]}=info;
  const drive=node.kind==='drive';
  const key=drive?'drive':'level', amount=node.params[key];
  const start=useRef(null);
  const [min,max]=drive?[0,36]:[-60,12];
  const set=n=>change({[key]:n});
  const label=drive?'Drive':'Output level';
  function adjust(e,first){
    if(first){
      start.current={v:amount,x:e.clientX,y:e.clientY,scale:e.currentTarget.getBoundingClientRect().width/(drive?287:288)};
      return;
    }
    const p=start.current;
    set(clamp(+(p.v+(e.clientX-p.x+p.y-e.clientY)/(p.scale*(drive?6:3))).toFixed(1),min,max));
  }
  function transfer(c) {
    c.lineWidth=1.5;
    line(c,[[20,69],[181,69]]); line(c,[[100,12],[100,125]]);
    const gain=10**(amount/20), mix=node.params.mix;
    const output=x=>(1-mix)*x+mix*Math.tanh(clamp(x*gain,-8,8))/Math.sqrt(gain);
    c.lineWidth=3.5;
    const pts=Array.from({length:161},(_,i)=>[20+i,69-46*output(i/80-1)/output(1)]);
    line(c,pts);
  }
  function meter(c,ink) {
    // Show trim while idle. MIDI can produce sound even with the transport stopped.
    const live=playing||peaks[0]>0||peaks[1]>0;
    c.lineWidth=2;c.fillStyle=ink;
    for(let side=0;side<2;side++){
      const y=66+35*side;
      const fraction=live?clamp(peaks[side]):clamp((amount-min)/(max-min));
      for(let i=0;i<14;i++){
        const x=58+i*15.2;
        c.strokeRect(x,y,10,17);
        if(i<Math.round(14*fraction))c.fillRect(x,y,10,17);
      }
    }
  }
  return <div className={drive?'pg-drive':'pg-output'}
      {...keys(label,amount,min,max,1,set,amount+' dB')} {...move(adjust)}
      title={label+' (drag or use the arrow keys to adjust)'}>
    <Plot info={info} w={drive?287:288} h={drive?136:137} draw={drive?transfer:meter}
      deps={drive?[amount,node.params.mix]:[amount,playing,peaks[0],peaks[1]]}/>
    <strong className={drive&&String(Math.abs(amount)).length>2?'pg-fine':undefined}>{db(amount)}</strong>
    {!drive&&<><span style={{top:61}}>L</span><span style={{top:96}}>R</span></>}
  </div>;
}

const components={sequencer:Steps,oscillator:Oscillator,filter:Filter,adsr_envelope:Envelope,drive:Decibels,output:Decibels,clock:Modulator,lfo:Modulator};
export function Graph(info){
  const Content=components[info.node.kind]??Generic;
  return <div className="pc-graph"><Content info={info}/></div>;
}
