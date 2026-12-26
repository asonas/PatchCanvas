import {useEffect,useRef,useState} from 'react'
import {ArrowRightIcon,CaretDownIcon,CopyIcon,PlugsIcon,TrashIcon,XSquareIcon} from '@phosphor-icons/react'
import {sequence,sequenceEdit,shape} from './modules'
import {setLength} from './notes'
import './inspector.css'

const names={saw:'Sawtooth',lowpass:'Low-pass',highpass:'High-pass',bandpass:'Band-pass'}
const label=s=>names[s]??s.charAt(0).toUpperCase()+s.slice(1)
const round=n=>Number(n.toPrecision(4))
const masterKeys=['level',...Array.from({length:8},(_,i)=>'macro'+(i+1))]

function Numeric({param,value,update,gesture}) {
  const {name,min,max,unit,step,log}=param
  const [draft,setDraft]=useState(null)
  const ratio=log?Math.log(value/min)/Math.log(max/min):value
  const interval=step>0?step:(max-min)/1000
  const plain=round(value)
  function commit() {
    if(draft!==null&&draft!==''&&Number.isFinite(+draft)&&+draft!==plain){
      const n=step>0?min+Math.round((+draft-min)/step)*step:+draft
      update(Math.max(min,Math.min(max,n)))
    }
    setDraft(null)
  }
  return <div className="ins-row">
    <span>{name}</span>
    <input type="range" min={log?0:min} max={log?1:max} step={log ? .001 : interval}
      aria-label={name} aria-valuetext={plain+(unit?' '+unit:'')} value={ratio}
      {...gesture} onChange={e=>update(round(log?min*(max/min)**+e.target.value:+e.target.value))}/>
    <div className="ins-number">
      <input type="number" min={min} max={max} step={step>0?step:'any'}
        value={draft??plain} aria-label={name+' value'+(unit?' ('+unit+')':'')}
        onFocus={e=>e.target.select()} onChange={e=>setDraft(e.target.value)}
        onBlur={commit} onKeyDown={e=>{if(e.key==='Enter')e.currentTarget.blur()}}/>
      {unit&&<span>{unit}</span>}
    </div>
  </div>
}

function Setting({param,value,change}) {
  const {key,name,choices}=param
  const update=n=>change({[key]:n})
  if(!choices?.length)return <Numeric param={param} value={value} update={update}/>
  return <label className="ins-row">
    <span>{name}</span>
    <select aria-label={name} value={value} onChange={e=>update(+e.target.value)}>
      {choices.map((v,i)=><option key={i} value={i}>{label(v)}</option>)}
    </select>
    <CaretDownIcon size={15} weight="fill" aria-hidden="true"/>
  </label>
}

function HostControl({id,param}) {
  const drag=useRef(false)
  const api=window.ferritron
  function begin(e) {
    if(e.button!==0||!e.isPrimary||drag.current)return
    e.currentTarget.setPointerCapture(e.pointerId)
    drag.current=true
    api.begin(id)
  }
  function end() {
    if(!drag.current)return
    drag.current=false
    api.end(id)
  }
  useEffect(()=>{
    window.addEventListener('blur',end)
    return ()=>{window.removeEventListener('blur',end);end()}
  },[id,api])
  const update=value=>drag.current?api.set(id,value):api.edit(id,value)
  const gesture={onPointerDown:begin,onPointerUp:end,onPointerCancel:end,onLostPointerCapture:end,onBlur:end}
  const name=id==='level'?'Level':'Macro '+id.slice(5)
  return <Numeric param={{...param,name,step:id==='level' ? .1 : .001}}
    value={param.value} gesture={gesture} update={update}/>
}

function ModuleID({id,command}) {
  const [name,setName]=useState(id)
  const valid=/^[a-z][a-z0-9_-]*$/.test(name)
  return <form className="ins-id" onSubmit={e=>{
    e.preventDefault()
    if(valid&&name!==id)command('rename',{id,name})
  }}>
    <label>ID
      <input aria-label="Module ID" value={name} autoCapitalize="off" spellCheck={false}
        aria-invalid={!valid} onChange={e=>setName(e.target.value)}/>
    </label>
    <button disabled={!valid||name===id}>Rename</button>
    {!valid&&<p role="alert">Start with a lowercase letter. Use a-z, digits, underscores or hyphens.</p>}
  </form>
}

function ModuleSettings({node,spec,links,command,change}) {
  const connected=links.filter(c=>c.from===node.id||c.to===node.id)
  const params=node.kind==='sequencer'?spec.params.filter(p=>p.key==='steps'):spec.params
  function apply(edit) {
    if(node.kind!=='sequencer')return change(edit)
    // A length drag can pass through 9-15. Initialize the full second half only once.
    const count=edit.steps
    const length=node.params.steps<=8&&count>8?16:count
    change({...sequenceEdit(node,setLength(sequence(node),length)),steps:count})
  }
  return <>
    <h3>{shape(node).title}</h3>
    <ModuleID id={node.id} command={command}/>
    {params.map(p=><Setting key={p.key} param={p} value={node.params[p.key]} change={apply}/>)}
    <div className="ins-actions">
      <button onClick={()=>command('duplicate',{ids:[node.id]})}><CopyIcon size={17}/>Duplicate</button>
      <button onClick={()=>command('remove',{ids:[node.id]})}><TrashIcon size={17}/>Remove</button>
    </div>
    <h3 className="ins-connections">Connections</h3>
    {!connected.length&&<p>No connections</p>}
    {connected.map(c=>{
      const a=c.from+'.'+c.out,b=c.to+'.'+c.in
      const title='Disconnect '+a+' from '+b
      return <div key={title} className="ins-link">
        <span title={a}>{a}</span><ArrowRightIcon aria-hidden="true" size={14}/><span title={b}>{b}</span>
        <button aria-label={title} title={title} onClick={()=>command('disconnect',c)}><PlugsIcon size={19}/></button>
      </div>
    })}
  </>
}

export function Inspector({node,spec,links,host,change,command,close}) {
  const selected=node&&spec
  const [master,setMaster]=useState(false)
  const showMaster=!selected||master
  return <aside className="inspector" aria-label="Inspector">
    <header>
      <button title="Close Inspector" aria-label="Close Inspector" onClick={close}><XSquareIcon size={22}/></button>
      <h2>Inspector</h2>
    </header>
    <div className="ins-switch" role="group" aria-label="Inspector view">
      <button disabled={!selected} aria-pressed={!showMaster} onClick={()=>setMaster(false)}>Module</button>
      <button aria-pressed={showMaster} onClick={()=>setMaster(true)}>Master</button>
    </div>
    <div className="ins-body" key={showMaster?'master':'module-'+node.id}>
      {showMaster?<>{masterKeys.map(id=>host?.[id]&&<HostControl key={id} id={id} param={host[id]}/>)}
        {!selected&&<p>Select a module on the canvas to edit its settings.</p>}
      </>:<ModuleSettings node={node} spec={spec} links={links} change={change} command={command}/>}
    </div>
  </aside>
}
