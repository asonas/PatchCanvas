import React,{useEffect,useMemo,useRef,useState} from 'react'
import {CaretDownIcon as Caret,CursorIcon,HandPalmIcon,BezierCurveIcon,PlusIcon,StopIcon,PlayIcon,SlidersHorizontalIcon,GearSixIcon,ListIcon,XSquareIcon,SquareIcon,MinusSquareIcon} from '@phosphor-icons/react'
import {Graph} from './Graphs'
import {shape,sequence} from './modules'
import {Palette} from './Palette'
import {Wires,Scope} from './Signal'
import {Inspector} from './Inspector'
import {clamp,anchors,mainSequence,connection,positions,portID,fit} from './layout'
import {useInstrument,send} from './native'

const size=()=>({w:innerWidth,h:innerHeight})
const Grip=()=> <ListIcon weight="regular" preserveAspectRatio="none" aria-hidden="true" className="grip"/>
const Pop=({children,side=''})=><div className={'popup '+side}>{children}</div>
const Option=({children,hint,click,disabled=false})=><button disabled={disabled} onClick={click}>{children}{hint&&<kbd>{hint}</kbd>}</button>

// Mark a sparse subset of the 16-unit snap points. Keep the cable channels clear.
const Marks=React.memo(function Marks({view:{x,y,s},w,h,nodes}){
 const spacing=16*22*Math.max(1,2**Math.ceil(Math.log2(.5/s)))
 const marks=[]
 for(let i=64+Math.floor((-x/s-64)/spacing)*spacing;i<(w-x)/s;i+=spacing){
   for(let j=176+Math.floor((-y/s-176)/spacing)*spacing;j<(h-y)/s;j+=spacing){
     if(nodes.some(n=>i>n.x-80&&i<n.x+shape(n).w+80&&j>n.y-43&&j<n.y+shape(n).h+43))continue
     const size=clamp(18*s,9,19)/s
     marks.push(<PlusIcon key={i+'-'+j} className="registration" size={size} style={{left:i-size/2,top:j-size/2}}/>)
   }
 }
 return marks
})


// Audio levels arrive twenty times a second. Only meters and the sequencers
// whose playheads moved need to update their controls on each such tick.
const ModuleBody=React.memo(function ModuleBody({node,spec,view,actions,playing,step,peaks,colors}){
 return <Graph node={node} spec={spec} change={p=>actions.current.change(node.id,p)}
   play={()=>actions.current.play()} seek={k=>actions.current.seek(node,k)}
   expand={()=>actions.current.focusSteps(node)} enlarged={view.enlarged===node.id}
   playing={playing} step={step} peaks={peaks} scale={view.s} {...colors}/>
})

function Confirm({request,close}){
 const ref=useRef()
 useEffect(()=>{ref.current.showModal()},[])
 return <dialog className="confirm" ref={ref} onCancel={close} aria-labelledby="confirm-title">
   <h2 id="confirm-title">{request.title}</h2>
   <p>{request.detail}</p>
   <footer><button onClick={close}>Cancel</button>
   <button onClick={()=>{close();request.then()}}>{request.action}</button></footer>
 </dialog>
}

function Meters({peaks}){
 return <div className="meters" aria-label="Master output">
   {['L','R'].map((letter,i)=><div key={letter}><b>{letter}</b>
     {Array.from({length:30},(_,j)=><span key={j} className={j<Math.ceil(Math.sqrt(peaks[i])*30)?'on':''}/>)}
   </div>)}
 </div>
}

export function App(){
 const [{w,h},resize]=useState(size)
 const [focus,setFocus]=useState(null),[menu,setMenu]=useState(null),[tool,setTool]=useState('pointer')
 const [pending,choose]=useState(null),[cursor,moveCursor]=useState(null)
 const [camera,setCamera]=useState(null),[folds,fold]=useState({}),[preview,setPreview]=useState(null)
 const [inspect,showInspector]=useState(false),[request,confirm]=useState(null)
 const drag=useRef(),board=useRef()
 function dismiss(){setMenu(null);choose(null);moveCursor(null);drag.current=null;setPreview(null)}
 function reset(id,initial){dismiss();setCamera(null);setFocus(id);fold(initial);setTool('pointer')}
 const {patch,tick,command,change,playing,play,host,colors,recolor,message,status,chooseFile}=useInstrument(reset)
 const {links,catalog}=patch
 const specs=useMemo(()=>Object.fromEntries(catalog.map(c=>[c.kind,c])),[catalog])
 const nodes=useMemo(()=>patch.nodes.map(n=>({...n,collapsed:!!folds[n.id],...(preview?.id===n.id?preview:{})})),[patch.nodes,folds,preview])
 const selected=nodes.find(n=>n.id===focus)
 const ports=useMemo(()=>anchors(nodes,specs,focus),[nodes,specs,focus])
 const clock=nodes.find(n=>n.kind==='clock')
 const bpm=clock?+(clock.params.rate*15).toFixed(1):null
 const seq=mainSequence(nodes,camera?.enlarged??focus)
 const vals=useMemo(()=>seq&&sequence(seq).values,[seq])
 const seek=(n,step)=>command('seek',{id:n.id,step:clamp(step,0,n.params.steps-1)})
 const ui=clamp(Math.min(w/1606,h/979),.74,1.22)
 const center={x:w/2,y:h/2+20*ui}
 const cam=camera??fit(nodes,w,h,ui),s=cam.s
 const view=useMemo(()=>({s,x:center.x-cam.x*s,y:center.y-cam.y*s}),[s,center.x,center.y,cam.x,cam.y])
 const graphView=useMemo(()=>({s,enlarged:cam.enlarged}),[s,cam.enlarged])
 const actions=useRef()
 actions.current={change,play,seek,focusSteps}
 const world=(x,y)=>({x:(x-view.x)/s,y:(y-view.y)/s})
 const toggle=m=>setMenu(old=>old===m?null:m)
 function focusSteps(n){
   if(cam.enlarged===n.id){setCamera(cam.previous);return}
   const rect=shape(n)
   setCamera({x:n.x+rect.w/2,y:n.y+rect.h/2,s:Math.min((w-100)/rect.w,(h-282*ui)/rect.h,2.6),
     enlarged:n.id,previous:cam.previous??camera})
   setFocus(n.id)
 }
 function zoom(scale,x=center.x,y=center.y){
   const z=clamp(scale,.045,3.25)
   const p=world(x,y)
   setCamera({s:z,x:p.x-(x-center.x)/z,y:p.y-(y-center.y)/z})
 }
 function replace(then){
   dismiss()
   if(!patch.dirty){then();return}
   confirm({title:'Discard unsaved changes?',detail:'Save your current patch first if you want to keep your edits.',action:'Discard',then})
 }
 function save(as=false){
   dismiss()
   if(as||!patch.file){chooseFile(true);return}
   const then=()=>command('save')
   if(patch.diskChanged)confirm({title:'Replace the file on disk?',detail:'The file changed outside Patch Canvas. Saving will overwrite those changes.',action:'Replace',then})
   else then()
 }
 function act(kind,args={}){
   dismiss()
   if(kind==='rename')setFocus(args.name)
   if((kind==='duplicate'||kind==='remove')&&patch.projected){
      send('begin');send('move',{positions:positions(nodes)});command(kind,args);send('end')
   }else command(kind,args)
 }
 function add(module){
   const {w:ww,h:hh}=shape({kind:module})
   let best=Infinity,pos
   for(let i=-10;i<=10;i++)for(let j=-8;j<=8;j++){
     const x=Math.round((cam.x-ww/2+i*65)/8)*8,y=Math.round((cam.y-hh/2+j*65)/8)*8
     const collisions=nodes.filter(m=>x+ww+24>m.x&&x<m.x+shape(m).w+24&&y+hh+24>m.y&&y<m.y+shape(m).h+24)
     const score=i*i+j*j+100*collisions.length
     if(score<best){best=score;pos={x,y}}
   }
   if(patch.projected){send('begin');send('move',{positions:positions(nodes)})}
   act('add',{module,...pos})
   if(patch.projected)send('end')
   setCamera(null);setTool('pointer')
 }
 function move(n,point){
   const updated={id:n.id,...point}
   command('move',{positions:positions(patch.projected?nodes.map(m=>m.id===n.id?updated:m):[updated])})
 }
 const drop=id=>{if(id){act('remove',{ids:[id]});setFocus(null);if(cam.enlarged===id)setCamera(null)}}
 function collapse(n){
   setCamera(cam.enlarged===n.id?null:cam)
   fold({...folds,[n.id]:!n.collapsed})
 }
 function chooseTool(t){
   if(t==='wire'&&cam.enlarged)setCamera(cam.previous)
   dismiss();setTool(t)
 }
 function link(a,b){
   dismiss()
   if(portID(a)===portID(b))return
   const patchCord=connection(a,b)
   if(!patchCord){status('Choose an output and an input.');return}
   const exists=links.some(l=>Object.keys(patchCord).every(key=>l[key]===patchCord[key]))
   command(exists?'disconnect':'connect',patchCord)
 }
 function unlink(p){
   const matches=links.filter(l=>p.key===l[p.dir]&&p.id===(p.dir==='in'?l.to:l.from))
   if(matches.length===1)act('disconnect',matches[0])
   else if(matches.length){setFocus(p.id);showInspector(true);status('Choose a cable in the inspector.')}
 }
 function portPoint(p){
    const n=nodes.find(m=>m.id===p.id)
    return {x:n.x+p.x,y:n.y+p.y}
 }
 function startPort(e,p){
   e.stopPropagation()
   if(e.button!==0)return
   if(pending){link(pending,p);return}
   setMenu(null);choose(p);moveCursor(portPoint(p))
   drag.current={type:'wire',p,x:e.clientX,y:e.clientY}
   board.current.setPointerCapture(e.pointerId)
 }
 function begin(e,n){
   if((e.button!==0&&e.button!==1)||!e.isPrimary)return
   setMenu(null)
   if(tool==='hand'||e.button===1||!n){
     if(!n&&tool!=='hand')setFocus(null)
     choose(null)
     drag.current={type:'pan',x:e.clientX,y:e.clientY,start:cam}
   }else{
     setFocus(n.id)
     if(!e.target.closest('.handle')||e.target.closest('button'))return
     drag.current={type:'node',n,x:e.clientX,y:e.clientY}
   }
   const owner=drag.current.type==='node'?e.target.closest('.handle'):board.current
   owner.setPointerCapture(e.pointerId)
 }
 function moving(e){
   const d=drag.current
   if(pending)moveCursor(world(e.clientX,e.clientY))
   if(!d)return
   const dx=e.clientX-d.x,dy=e.clientY-d.y
   if(d.type==='pan')setCamera({...d.start,x:d.start.x-dx/s,y:d.start.y-dy/s})
   if(d.type==='node'){
      if(!camera)setCamera(cam)
      const grid=e.shiftKey?16:1
      const snap=v=>Math.round(v/grid)*grid
      d.point={x:snap(d.n.x+dx/s),y:snap(d.n.y+dy/s)}
      setPreview({id:d.n.id,...d.point})
   }
 }
 function end(e){
   const d=drag.current
   drag.current=null
   if(d?.type==='node'&&d.point){move(d.n,d.point);setPreview(null)}
   if(d?.type==='wire'){
     const hit=document.elementFromPoint(e.clientX,e.clientY)?.closest('.port')
     const p=ports.find(p=>portID(p)===hit?.dataset.port)
     if(p&&portID(p)!==portID(d.p))link(d.p,p)
     else if(Math.hypot(e.clientX-d.x,e.clientY-d.y)>7)dismiss()
   }
 }

 useEffect(()=>{
   const resized=()=>resize(size())
   window.addEventListener('resize',resized)
   return ()=>window.removeEventListener('resize',resized)
 },[])
 useEffect(()=>{
   function wheel(e){
     if(menu||request||e.target.closest('input,select,dialog,aside'))return
     e.preventDefault()
     if(e.ctrlKey||e.metaKey||e.altKey)zoom(s*Math.exp(-clamp(e.deltaY,-90,90)*.009),e.clientX,e.clientY)
     else setCamera({...cam,x:cam.x+e.deltaX/s,y:cam.y+e.deltaY/s})
   }
   function keydown(e){
     if(!host||menu==='palette'||request||e.isComposing||e.target.closest('input,select,textarea,dialog'))return
     const k=e.key.toLowerCase(),cmd=e.metaKey||e.ctrlKey
     if(k==='escape'){
       if(!menu&&!pending){
         if(inspect)showInspector(false)
         else if(cam.enlarged)setCamera(cam.previous)
       }
       dismiss();setTool('pointer')
     }
     else if(cmd&&k==='z')act(e.shiftKey?'redo':'undo')
     else if(cmd&&k==='s')save(e.shiftKey)
     else if(cmd&&k==='o')replace(()=>chooseFile(false))
     else if(cmd&&k==='d'&&selected)act('duplicate',{ids:[focus]})
     else if(cmd)return
     else if(k===' '&&!e.target.closest('button')){if(!e.repeat)play()}
     else if(k==='f'){dismiss();setCamera(null)}
     else if(k==='v')chooseTool('pointer')
     else if(k==='h')chooseTool('hand')
     else if(k==='c')chooseTool('wire')
     else if(k==='a')toggle('add')
     else if(k==='i')showInspector(!inspect)
     else if(k===','||k==='p')toggle('palette')
     else if(k==='+'||k==='=')zoom(s*1.2)
     else if(k==='-')zoom(s/1.2)
     else if((k==='delete'||k==='backspace')&&selected)drop(focus)
     else return
     e.preventDefault()
   }
   window.addEventListener('wheel',wheel,{passive:false});window.addEventListener('keydown',keydown)
   return ()=>{window.removeEventListener('wheel',wheel);window.removeEventListener('keydown',keydown)}
 })
 if(!host||!catalog.length)return <div className="boot">{message||(host?'Opening Patch Canvas…':'Open this editor in Patch Canvas.')}</div>
 const fileName=patch.file?.split(/[\\/]/).pop()??patch.name+'.patch'
 const isolated=cam.enlarged&&nodes.some(n=>n.id===cam.enlarged&&!n.collapsed)
 const title=tool==='wire'?'Select an output and an input. Select the same pair again to disconnect.':''
 return <main className="app" style={{'--paper':colors.paper,'--ink':colors.ink,'--ui':ui}} onPointerDown={e=>{if(!e.target.closest('.hud,dialog'))setMenu(null)}}>
 <div className={'board '+tool} ref={board} onPointerDown={e=>{if(!e.target.closest('.module,button'))begin(e)}} onPointerMove={moving} onPointerUp={end} onPointerCancel={dismiss}>
   {!isolated&&<Wires {...{nodes,links,ports,view,pending,cursor,tool}} {...colors}/>}
   <div className="space" style={{transform:'translate('+view.x+'px,'+view.y+'px) scale('+s+')'}}>
   <Marks {...{w,h,view,nodes}}/>
   {!nodes.length&&<button className="empty" onClick={()=>toggle('add')}>Add a Module</button>}
   {nodes.map(n=>{
    if(isolated&&n.id!==cam.enlarged)return null
    const {w:width,h:height,title}=shape(n)
    const name=n.kind==='sequencer'&&nodes.some(m=>m!==n&&m.kind===n.kind)?'Steps · '+n.id.replaceAll('_',' '):title
    return <section key={n.id} data-node={n.id} className={'module '+(focus===n.id?'chosen ':'')+(n.collapsed?'fold':'')} aria-label={name}
      style={{left:n.x,top:n.y,width,height}} onPointerDownCapture={()=>{if(tool!=='hand')setFocus(n.id)}} onPointerDown={e=>{if(!e.target.closest('.port'))begin(e,n)}}>
      <div className="handle" tabIndex={0} role="group" aria-label={'Move '+name} title="Drag to move. Hold Shift to snap to the grid. Double-click to collapse or expand."
        onFocus={()=>setFocus(n.id)}
        onKeyDown={e=>{
          if(e.target!==e.currentTarget)return
          const dir={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key]
          if(dir){e.preventDefault();const step=e.shiftKey?16:1;setCamera(cam);move(n,{x:n.x+dir[0]*step,y:n.y+dir[1]*step})}
          if(e.key==='Enter')collapse(n)
        }}
        onDoubleClick={e=>{if(!e.target.closest('button'))collapse(n)}}>
        <button title={'Delete '+name} aria-label={'Delete '+name} onClick={()=>drop(n.id)}><XSquareIcon size={26}/></button>
        <Grip/><strong>{name}</strong><Grip/>
        <button title={n.collapsed?'Expand':'Collapse'} aria-label={(n.collapsed?'Expand ':'Collapse ')+name} onClick={()=>collapse(n)}>{n.collapsed?<MinusSquareIcon size={25}/>:<SquareIcon size={25}/>}</button>
      </div>
      {!n.collapsed&&<div className="contents"><ModuleBody node={n} spec={specs[n.kind]} actions={actions}
        view={graphView} playing={playing} step={tick.steps[n.id]??0} peaks={n.kind==='output'?tick.peaks:null} colors={colors}/></div>}
      {!isolated&&ports.filter(p=>p.id===n.id).map((p,i)=>{
        const desc=n.id+(p.dir==='in'?' input ':' output ')+p.key+' ('+p.signal+')'
        return <button key={i} aria-label={desc} title={desc+' · Right-click to disconnect'} data-dir={p.dir} data-port={portID(p)} data-label={p.key.replaceAll('_',' ')} data-signal={p.signal}
          className={'port '+(pending&&portID(pending)===portID(p)?'picked':'')}
          style={{left:p.x-2,top:p.y-2}} onPointerDown={e=>startPort(e,p)}
          onClick={e=>{if(!e.detail){if(pending)link(pending,p);else{choose(p);moveCursor(portPoint(p))}}}}
          onContextMenu={e=>{e.preventDefault();unlink(p)}}/>
      })}
    </section>
   })}
   </div>
 </div>
 <div className="hud file">
   <button className="filebtn framed" title={patch.file??fileName} aria-expanded={menu==='file'} onClick={()=>toggle('file')}>Patch Canvas <span>/</span> <span className="filename">{patch.dirty?'* ':''}{fileName}</span> <Caret size={21} weight="fill"/></button>
   {menu==='file'&&<Pop>
    <Option click={()=>setMenu('presets')} hint="›">Presets</Option>
    <hr/>
    <Option click={()=>act('undo')} hint="⌘Z" disabled={!patch.canUndo}>Undo</Option>
    <Option click={()=>act('redo')} hint="⇧⌘Z" disabled={!patch.canRedo}>Redo</Option>
    <hr/><Option click={()=>replace(()=>command('new'))}>New Patch</Option>
    <Option click={()=>replace(()=>chooseFile(false))} hint="⌘O">Open Patch…</Option>
    <Option click={()=>save()} hint="⌘S">Save</Option>
    <Option click={()=>save(true)} hint="⇧⌘S">Save As…</Option>
    {patch.file&&<Option click={()=>replace(()=>command('reload'))}>Reload from Disk</Option>}
    <hr/><Option click={()=>act('arrange')} disabled={!nodes.length}>Arrange Modules</Option>
    <Option click={()=>setMenu('help')}>Quick Guide</Option>
   </Pop>}
   {menu==='presets'&&<Pop>
    <Option click={()=>setMenu('file')}>‹ Presets</Option><hr/>
    {patch.presets.map((p,i)=><Option key={p.id} hint={i===patch.preset?'Current':''} click={()=>replace(()=>command('preset',{index:i}))}>{p.name}</Option>)}
   </Pop>}
   {menu==='help'&&<Pop side="help"><button aria-label="Close Quick Guide" onClick={()=>setMenu(null)}>Quick Guide <XSquareIcon size={20}/></button>
   <p><strong>Steps</strong> plays one note per column. Click a cell to add a note, or click it again for a rest. Drag to draw notes. Use the arrow keys to move and Enter to toggle a note. Click a step number to jump to it.</p>
   <p><strong>Pitch</strong> follows the root and scale above the grid. Switch between ABC and Do Re Mi in the top-left corner. Note names assume a 55 Hz oscillator.</p>
   <p><strong>Length</strong> switches between 8 and 16 steps. The first switch to 16 copies the first eight steps. Later changes keep your edits. Use the arrows in the top right to zoom in. Press Esc to return.</p>
   <p><strong>Move</strong> a module by dragging its title bar or using the arrow keys on the title bar. Hold Shift while dragging to snap to the grid. Drag empty space to pan.</p>
   <p><strong>Connect</strong> two ports, then select the same pair again to disconnect. Solid lines carry audio. Dashed lines carry control signals.</p>
   <p><strong>Sound</strong> settings are on each module. Select a waveform to change it. Drag the filter point sideways for cutoff or vertically for resonance. Output meters show gain when stopped and signal level during playback.</p>
   <p><strong>Shortcuts</strong><br/>Space Play or stop<br/>V Select  ·  H Pan  ·  C Connect<br/>A Add module  ·  P Colors  ·  I Inspector<br/>F Zoom to fit  ·  + / − Zoom in or out</p>
   <p><strong>Inspector</strong> lets you rename a module, adjust its parameters and disconnect cables. Open Master for output gain and automation macros.</p>
   <p><strong>Tempo</strong> uses the first clock at four pulses per beat. The top strip follows the selected sequencer, or shows master output if there are no steps.</p>
   <p>Use <strong>Save As</strong> to store a .patch file. Colors are shared across instances.</p></Pop>}
 </div>
 <div className="hud transport framed">
   <button aria-label="Stop" title="Stop" aria-pressed={!playing} onClick={()=>{if(playing)play()}}><StopIcon size={28} weight="fill"/></button>
   <button aria-label="Play" title="Play" aria-pressed={playing} onClick={()=>{if(!playing)play()}}><PlayIcon size={27} weight="fill"/></button>
   {clock&&<label className="tempo" title={clock.id+' · Four pulses per beat'}><input type="number" key={bpm} min={1.5} max={750} step={.1} aria-label="Tempo" defaultValue={bpm}
     onFocus={e=>e.target.select()} onKeyDown={e=>{if(e.key==='Enter')e.currentTarget.blur();if(e.key==='Escape'){e.currentTarget.value=bpm;e.currentTarget.blur()}}}
     onBlur={e=>{const next=clamp(+e.target.value||bpm,1.5,750);e.target.value=next;if(next!==bpm)change(clock.id,{rate:next/15})}}/> BPM</label>}
   {seq?<Scope {...colors} vals={vals} phase={((tick.steps[seq.id]??0)%vals.length+.5)/vals.length} seek={step=>seek(seq,step)} width={w}/>:<Meters peaks={tick.peaks}/>}
 </div>
 <div className="hud options">
    <button className="framed" data-palette-trigger title="Colors (P)" aria-label="Colors" onClick={()=>setMenu('palette')}><GearSixIcon size={29} weight="fill"/></button>
    <button className="framed" aria-label="Zoom" aria-expanded={menu==='zoom'} onClick={()=>toggle('zoom')}>{Math.round(s*100)}% <Caret weight="fill" size={19}/></button>
    {menu==='zoom'&&<Pop side="right"><Option click={()=>{dismiss();setCamera(null)}} hint="F">Zoom to Fit</Option><Option click={()=>zoom(s*1.2)} hint="+">Zoom In</Option><Option click={()=>zoom(s/1.2)} hint="−">Zoom Out</Option>{[.5,1,1.5,2].map(f=><Option key={f} click={()=>{zoom(f);setMenu(null)}}>{f*100}%</Option>)}</Pop>}
 </div>
 <div className="hud dock framed">
   {[[CursorIcon,'pointer','Select (V)'],[HandPalmIcon,'hand','Pan (H)'],[BezierCurveIcon,'wire','Connect (C)']].map(([Icon,t,label])=><button key={t} aria-label={label} title={label} aria-pressed={tool===t} onClick={()=>chooseTool(t)}><Icon size={33} weight={t==='pointer'?'fill':'regular'}/></button>)}
   <button title="Add Module (A)" aria-label="Add Module" aria-expanded={menu==='add'} onClick={()=>toggle('add')}><PlusIcon weight="bold" size={33}/></button>
   <button title="Inspector (I)" aria-label="Inspector" aria-pressed={inspect} onClick={()=>{dismiss();showInspector(!inspect)}}><SlidersHorizontalIcon size={33}/></button>
   {menu==='add'&&<Pop side="above">{catalog.map(({kind})=><Option key={kind} click={()=>add(kind)}>{shape({kind}).title}</Option>)}</Pop>}
 </div>
 {inspect&&<Inspector node={selected} spec={specs[selected?.kind]} links={links} host={host} command={act} change={params=>change(focus,params)} close={()=>showInspector(false)}/>}
 {(message||pending||title||patch.diskChanged)&&<div role="status" className="notice">{message||(pending?'Select the other port or press Esc to cancel.':title)||'File changed on disk. Reload or Save As to keep both versions.'}</div>}
 {menu==='palette'&&<Palette {...colors} onChange={recolor} onClose={()=>setMenu(null)}/>}
 {request&&<Confirm request={request} close={()=>confirm(null)}/>}
 </main>
}
