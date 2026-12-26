import React,{useRef,useState} from 'react'
import {ArrowsInSimpleIcon,ArrowsOutSimpleIcon,CaretDownIcon} from '@phosphor-icons/react'
import {baseNote,keys,modes,noteName,rows,retune,setLength} from './notes'
import {sequence,sequenceEdit} from './modules'
import './steps.css'

const RootOptions = React.memo(function RootOptions({mode,solfege}){
 return Array.from({length:4},(_,octave)=>
  <optgroup key={octave} label={'Octave '+octave}>
    {keys.map((_,i)=>{
      const note=12*(octave+1)+i
      return <option key={note} value={note}>{noteName(note,{mode,solfege,root:note})}</option>
    })}
  </optgroup>
 )
})

function Menu({label,value,update,children}){
  return <label className="seq-menu">
    <select aria-label={label} title={label} value={value} onChange={e=>update(e.target.value)}>
      {children}
    </select>
    <CaretDownIcon weight="fill" size={17} aria-hidden="true"/>
  </label>
}

export function Steps({info}){
  const {step,seek,expand,enlarged,playing}=info
  const node=sequence(info.node)
  const change=edit=>info.change(sequenceEdit(info.node,edit))
  const {root,mode,values}=node
  const notes=rows(node), count=values.length, active=step%count
  const grid=useRef(null), gesture=useRef(null)
  const [tab,setTab]=useState({column:0,pitch:values[0]})
  const tabPitch=notes.includes(tab.pitch)?tab.pitch:notes.at(-1)
  const tabColumn=Math.min(tab.column,count-1)
  const end=()=>{gesture.current=null}

  function setNote(column,pitch,erase=false,stroke){
    const target=erase?null:pitch
    const old=stroke?.pattern??values
    if(old[column]===target)return
    const pattern=old.slice()
    pattern[column]=target
    if(stroke)stroke.pattern=pattern
    change({values:pattern})
  }
  function start(e,column,pitch){
    if(e.button!==0||!e.isPrimary)return
    const el=e.currentTarget
    el.setPointerCapture(e.pointerId)
    el.focus({preventScroll:true})
    const stroke=gesture.current={pointer:e.pointerId,erase:values[column]===pitch,pattern:values}
    setNote(column,pitch,stroke.erase,stroke)
  }
  function drag(e){
    const stroke=gesture.current
    if(!stroke||e.pointerId!==stroke.pointer)return
    const hit=document.elementFromPoint(e.clientX,e.clientY)?.closest('.seq-pad')
    if(!hit||!grid.current.contains(hit))return
    setNote(+hit.dataset.col,+hit.dataset.pitch,stroke.erase,stroke)
  }
  function navigate(e,i,j){
    const dir={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key]
    if(dir){
      const column=Math.min(count-1,Math.max(0,i+dir[0]))
      const row=Math.min(notes.length-1,Math.max(0,j+dir[1]))
      grid.current.querySelector('[data-col="'+column+'"][data-pitch="'+notes[row]+'"]')?.focus({preventScroll:true})
    }else if(e.key==='Backspace'||e.key==='Delete')setNote(i,null,true)
    else if(e.key==='Enter'){if(!e.repeat)setNote(i,notes[j],values[i]===notes[j])}
    else if(e.key===' '){if(!e.repeat)info.play()}
    else return
    e.preventDefault()
    e.stopPropagation()
  }
  const expandTitle=enlarged?'Restore View':'Zoom to Steps'
  return <div className="seq" data-count={count} data-solfege={node.solfege} data-dense={notes.length>16}>
    <div className="seq-controls">
      <Menu label="Root Note" value={root} update={r=>change(retune(node,+r,mode))}><RootOptions mode={mode} solfege={node.solfege}/></Menu>
      <Menu label="Scale" value={mode} update={m=>change(retune(node,root,m))}>
        {Object.entries(modes).map(([id,[text]])=><option key={id} value={id}>{text}</option>)}
      </Menu>
      <div className="seq-length" role="group" aria-label="Sequence Length">
        {(count===8||count===16?[8,16]:[count,8,16]).map(n=><button key={n} aria-label={n+' steps'} title={n+' steps'} aria-pressed={n===count}
          onClick={()=>{if(n!==count)change(setLength(node,n))}}>{n}</button>)}
      </div>
      <button className="seq-expand" title={expandTitle} aria-label={expandTitle} onClick={expand}>
        {enlarged?<ArrowsInSimpleIcon size={25}/>:<ArrowsOutSimpleIcon size={25}/>}
      </button>
    </div>
    <div className="seq-roll" ref={grid} role="grid" aria-label="Step Sequencer" style={{'--columns':count,'--rows':notes.length}}
      onPointerMove={drag} onPointerUp={end} onPointerCancel={end} onLostPointerCapture={end}>
      <div className="seq-headers" role="row">
        <div role="columnheader" className="seq-corner">
          <button aria-label={node.solfege?'Show letter names':'Show solfège'}
            title={node.solfege?'Switch to letter names':'Switch to solfège'} onClick={()=>change({solfege:!node.solfege})}>{node.solfege?'ABC':'Do Re Mi'}</button>
        </div>
        {values.map((value,i)=><div key={i} role="columnheader" className="seq-head">
          <button onClick={()=>seek(i)} aria-label={'Jump to step '+(i+1)} title={'Step '+(i+1)+' · '+(value===null?'Rest':noteName(value+baseNote,node))}
            aria-current={i===active?'step':undefined}>{i+1}</button>
        </div>)}
      </div>
      {notes.map((pitch,j)=>{
        const label=noteName(baseNote+pitch,node)
        const tonic=(pitch+baseNote-root)%12===0
        return <div key={pitch} className="seq-row" role="row">
          <div role="rowheader" className={'seq-pitch'+(tonic?' tonic':'')} title={label}>
            {Number.isInteger(pitch)?label:<span className="seq-offset">{label}</span>}
          </div>
          {values.map((value,i)=>{
            const on=value===pitch
            return <div key={i} role="gridcell" className="seq-slot" aria-selected={on}>
              <button className="seq-pad" data-col={i} data-pitch={pitch}
                tabIndex={i===tabColumn&&pitch===tabPitch?0:-1} aria-label={'Step '+(i+1)+', '+label} aria-pressed={on}
                title={'Step '+(i+1)+' · '+label+(on?' · Click again for a rest':'')}
                onFocus={()=>setTab({column:i,pitch})}
                onPointerDown={e=>start(e,i,pitch)}
                onClick={e=>{if(!e.detail)setNote(i,pitch,on)}}
                onKeyDown={e=>navigate(e,i,j)}/>
            </div>
          })}
        </div>
      })}
      {active>=0&&<div aria-hidden="true" className={'seq-cursor'+(playing?' running':'')} style={{gridColumn:active+2}}/>}
    </div>
  </div>
}
