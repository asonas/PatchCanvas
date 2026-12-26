import {shape} from './modules.js'

export const clamp=(n,lo,hi)=>Math.min(hi,Math.max(lo,n))

// In Bass the two clock dividers and the chord transposition sequencer
// drive the main pattern. Leave their title bars in signal order above it.
const bassLayout={
  clock:[0,0],eighth:[362,69],bar:[900,69],bass_root:[1438,69],
  bass_line:[0,246],bass_saw:[548,246],bass_sub:[548,527],
  bass_filter:[878,246],bass_vca:[1544,246],bass_drive:[1544,466],
  bass_out:[1544,714],bass_env:[292,790],bass_sweep:[912,762]
}
export function defaultFolds(nodes) {
  const bass=nodes.some(n=>n.id==='bass_line'&&n.kind==='sequencer')&&
    nodes.some(n=>n.id==='bass_saw'&&n.kind==='oscillator')&&nodes.some(n=>n.id==='eighth'&&n.y===69)
  return bass?{eighth:true,bar:true,bass_root:true}:{}
}

// Older patches use a uniform grid of small tiles. Project these to resizable
// windows without dirtying the patch. The first move commits the whole layout
// in a single operation, so subsequent drags, undo and save use canvas units.
export function project(nodes) {
  if(!nodes.length)return nodes
  // The song presets round some row coordinates to the nearest eight units.
  const grid=[184,208].find(dx=>nodes.every(n=>{
    const dy=dx===184?82:92
    return n.x%dx===0 && Math.abs(n.y-Math.round(n.y/dy)*dy)<=4
  }))
  if(!grid||nodes.length===1)return nodes
  if(nodes.length===Object.keys(bassLayout).length&&nodes.every(n=>Object.hasOwn(bassLayout,n.id))){
    const mapped=nodes.map(n=>({...n,x:bassLayout[n.id][0],y:bassLayout[n.id][1]}))
    const folded=defaultFolds(mapped)
    return mapped.map(n=>({...n,collapsed:!!folded[n.id]}))
  }
  const columns=new Map()
  for(const n of nodes){
    if(!columns.has(n.x))columns.set(n.x,[])
    columns.get(n.x).push(n)
  }
  const cols=[...columns.entries()].sort(([a],[b])=>a-b).map(([x,items])=>{
    const list=items.sort((a,b)=>a.y-b.y)
    return {list,w:Math.max(...list.map(n=>shape(n).w)),
      h:list.reduce((sum,n)=>sum+shape(n).h+64,-64)}
  })
  const height=Math.max(...cols.map(c=>c.h))
  const positions=new Map()
  let left=0
  for(const {list,w,h} of cols){
    let top=(height-h)/2
    for(const n of list){
      const rect=shape(n)
      positions.set(n.id,{x:Math.round(left+(w-rect.w)/2),y:Math.round(top)})
      top+=rect.h+64
    }
    left+=w+86
  }
  return nodes.map(n=>({...n,...positions.get(n.id)}))
}

export function fit(nodes,w,h,ui) {
  if(!nodes.length)return {x:0,y:0,s:1}
  let left=Infinity,right=-Infinity,top=Infinity,bottom=-Infinity
  for(const n of nodes){
    const r=shape(n)
    left=Math.min(left,n.x);right=Math.max(right,n.x+r.w)
    top=Math.min(top,n.y);bottom=Math.max(bottom,n.y+r.h)
  }
  return {x:(left+right)/2,y:(top+bottom)/2,
    s:Math.min((w-88*ui)/(right-left),(h-276*ui)/(bottom-top),1.35)}
}

export const positions=nodes=>nodes.map(({id,x,y})=>({id,x:Math.round(x),y:Math.round(y)}))
export const portID=p=>JSON.stringify([p.id,p.dir,p.key])
export function anchors(nodes,specs,focus){
  return nodes.flatMap(n=>{
    const {w,h}=shape(n),spec=specs[n.kind]
    const edge=focus===n.id?7:0
    function side(list,dir){
      return list.map((p,i)=>({
        id:n.id,dir,...p,x:dir==='in'?-edge:w+edge,
        y:n.collapsed?h*(i+1)/(list.length+1):32+(h-32)*(i+1)/(list.length+1)
      }))
    }
    return [...side(spec.inputs,'in'),...side(spec.outputs,'out')]
  })
}
export function connection(a,b){
  if(!a||!b||a.dir===b.dir)return null
  const [out,input]=a.dir==='out'?[a,b]:[b,a]
  return {from:out.id,out:out.key,to:input.id,in:input.key}
}

export function mainSequence(nodes,focus) {
  const items=nodes.filter(n=>n.kind==='sequencer')
  return items.find(n=>n.id===focus)??items.find(n=>n.id.endsWith('_line'))??
    items.find(n=>n.params.steps>=8)??items[0]
}
