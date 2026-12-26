import React,{useLayoutEffect,useRef} from 'react'
import {shape} from './modules'

function draw(canvas,fn){
  const box=canvas.getBoundingClientRect(),dpr=window.devicePixelRatio||1
  if(!box.width||!box.height)return
  const w=Math.round(box.width*dpr),h=Math.round(box.height*dpr)
  if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h}
  const c=canvas.getContext('2d')
  c.resetTransform();c.clearRect(0,0,w,h)
  c.scale(dpr,dpr);fn(c,box.width,box.height)
}
export function Wires({nodes,links,ports,view,ink,paper,pending,cursor,tool}){
 const ref=useRef(null)
 useLayoutEffect(()=>draw(ref.current,(c)=>{
    c.translate(view.x,view.y);c.scale(view.s,view.s)
    const windows=nodes.map(n=>({id:n.id,left:n.x,top:n.y,right:n.x+shape(n).w,bottom:n.y+shape(n).h}))
    const anchor=(id,dir,link)=>{
      const p=ports.find(t=>t.dir===dir&&t.key===link[dir]&&t.id===id)
      const n=nodes.find(v=>v.id===id)
      if(!p||!n)return
      return {...p,x:n.x+p.x,y:n.y+p.y,top:n.y,bottom:n.y+shape(n).h}
    }
    function wire(a,b,dashed){
      if(!a||!b)return
      const dx=b.x-a.x
      const span=Math.max(34,Math.min(230,Math.abs(dx)*.53))
      c.beginPath();c.moveTo(a.x,a.y)
      // Keep direct connections smooth. Longer routes use the free lane
      // nearest the two sockets, with a small bend where a cable changes axis.
      const x1=a.x+32,x2=b.x-(dx>500?(dashed?92:64):32)
      const turns=points=>{
        const path=[...points,[b.x,b.y]]
        points.forEach(([x,y],i)=>c.arcTo(x,y,...path[i+1],18))
        c.lineTo(b.x,b.y)
      }
      const between=windows.filter(n=>n.id!==a.id&&n.id!==b.id&&
        n.right>Math.min(x1,x2)&&n.left<Math.max(x1,x2))
      const straight=()=>c.bezierCurveTo(a.x+span,a.y,b.x-span,b.y,b.x,b.y)
      if(dx<0&&a.bottom<b.top){
        const previous=between.filter(n=>n.bottom<b.top&&n.top<=a.y)
        const y=Math.max(a.bottom,...previous.map(n=>n.bottom))+Math.min(32,(b.top-a.bottom)/2)
        const blocking=between.filter(n=>n.top>y&&n.bottom<b.top&&n.left<x2&&n.right>x2)
        if(blocking.length){
          const detour=Math.min(...blocking.map(n=>n.left))-52
          const lower=Math.max(...blocking.map(n=>n.bottom))+36
          turns([[x1,a.y],[x1,y+15],[detour,y+15],[detour,lower],[x2,lower],[x2,b.y]])
        }else turns([[x1,a.y],[x1,y],[x2,y],[x2,b.y]])
      }else if(dx<0&&b.bottom<a.top){
        const y=a.top-Math.min((a.top-b.bottom)/2,32)
        turns([[x1,a.y],[x1,y],[x2,y],[x2,b.y]])
      }else if(dx>145&&between.some(n=>n.top<Math.max(a.y,b.y)&&n.bottom>Math.min(a.y,b.y))){
        const lanes=between.flatMap(n=>[n.top-30,n.bottom+30])
          .filter(y=>between.every(n=>y<=n.top-18||y>=n.bottom+18))
          .sort((p,q)=>Math.abs(p-a.y)-Math.abs(q-a.y))
        const y=lanes[0]
        if(y!==undefined&&Math.abs(y-a.y)>25&&Math.abs(y-b.y)>25)
          turns([[x1,a.y],[x1,y],[x2,y],[x2,b.y]])
        else straight()
      }else straight()
      c.setLineDash([]);c.strokeStyle=paper;c.lineWidth=9;c.stroke()
      c.setLineDash(dashed?[10,6]:[]);c.strokeStyle=ink;c.lineWidth=dashed?3:3.7;c.stroke()
    }
    for(const link of links){
      const a=anchor(link.from,'out',link)
      wire(a,anchor(link.to,'in',link),a?.signal!=='audio')
    }
    if(pending&&cursor){
      const n=nodes.find(v=>v.id===pending.id)
      if(n){
        const start={...pending,x:n.x+pending.x,y:n.y+pending.y}
        if(pending.dir==='out')wire(start,cursor,pending.signal!=='audio')
        else wire(cursor,start,pending.signal!=='audio')
      }
    }
  }),[ports,view,ink,paper,cursor,pending,links,nodes,tool])
 return <canvas aria-hidden="true" className="wires" ref={ref}/>
}
export function Scope({ink,paper,vals,phase,seek,width}){
 const ref=useRef(null)
 const length=vals?.length??8
 useLayoutEffect(()=>draw(ref.current,(c,w,h)=>{
    const u=Math.min(w/459,h/55),mid=h/2
    c.fillStyle=ink
    const points=length===16?112:75
    for(let i=0;i<points;i++){
      const p=(i+.5)/points,beat=p*length,ix=Math.floor(beat)
      if(vals?.[ix]===null)continue
      const pitch=vals?.[ix]??0
      const accent=vals?(0.44+Math.min(.48,Math.abs(pitch)/25)):.03
      const amp=accent*Math.pow(Math.sin((beat-ix)*Math.PI),2)
      const a=amp*mid*.92
      const rows=Math.floor(a/Math.max(4.25,5.25*u))
      for(let j=-rows;j<=rows;j++){
        c.beginPath();c.arc(w*p,mid+j*Math.max(4.25,5.25*u),(1.18+.45*Math.sin(p*Math.PI)+.16*Math.max(0,2-Math.abs(j)))*Math.max(u,.52),0,Math.PI*2);c.fill()
      }
    }
    const mark=Math.max(u,.75),x=Math.max(7*mark,Math.min(w-7*mark,phase*w))
    c.fillRect(x-1.4*mark,5*mark,2.8*mark,h-6*mark)
    c.beginPath();c.moveTo(x-7*mark,1);c.lineTo(x+7*mark,1);c.lineTo(x,13*mark);c.fill()
 }),[ink,paper,phase,vals,width,length])
 return <button className="scope" title="Click to move the playhead" aria-label="Set playback position" onClick={e=>{
    const r=e.currentTarget.getBoundingClientRect();seek(e.detail?Math.floor((e.clientX-r.left)/r.width*length):0)
 }}><canvas ref={ref}/></button>
}
