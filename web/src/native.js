import {useEffect,useState,useRef} from 'react'
import {project,mainSequence,defaultFolds} from './layout.js'

const f=window.ferritron
const paletteKey='editor.colors'
const palette=()=>{
  const colors=f?.settings.get(paletteKey,null)
  return [colors?.ink,colors?.paper].every(v=>/^#[0-9a-f]{6}$/i.test(v))?colors:{ink:'#1e293b',paper:'#f1f5f9'}
}
export const send=(kind,props={})=>f.send({...props,kind})
const silent={peaks:[0,0],steps:{}}
const empty={nodes:[],links:[],catalog:[],presets:[],name:''}

export function useInstrument(reset){
  const [patch,setPatch]=useState(empty),[tick,setTick]=useState(silent)
  const [colors,setColors]=useState(palette)
  const [message,notify]=useState('')
  const [,refresh]=useState(0)
  const timer=useRef(),last=useRef(),drag=useRef(false),pending=useRef({})
  const resetting=useRef(false)
  function status(text){
    clearTimeout(timer.current);notify(text)
    timer.current=setTimeout(()=>notify(''),3700)
  }
  function end(){
    if(drag.current){
      send('end')
      if(Object.keys(pending.current).length){
        pending.current={}
        send('poll')
      }
    }
    drag.current=false
  }
  function command(kind,props={}){
    if(['new','preset','reload','arrange','open'].includes(kind))resetting.current=true
    if(kind==='save'&&!patch.dirty&&!patch.diskChanged){status('No unsaved changes.');return}
    send(kind,props)
    if(kind!=='seek'){
      pending.current={}
      send('poll')
    }
  }
  function change(id,params){
    if(!Object.keys(params).length)return
    const current=pending.current
    current[id]={...current[id],...params}
    setPatch(p=>({...p,dirty:true,nodes:p.nodes.map(n=>n.id===id?{...n,params:{...n.params,...params}}:n)}))
    send('set',{id,params})
    if(!drag.current){
      pending.current={}
      send('poll')
    }
  }
  async function chooseFile(save){
    if(!navigator.platform.startsWith('Win'))return send('choose',{save})
    const opts={title:save?'Save Patch':'Open Patch',name:save?patch.name+'.patch':'',
      filters:[{name:'Patch Canvas',extensions:['patch']}]}
    const path=await (save?f.saveFile(opts):f.openFile(opts))
    if(path)command(save?'saveAs':'open',{path})
  }
  useEffect(()=>{
    if(!f)return
    f.onChange(()=>refresh(n=>n+1))
    f.settings.onChange(key=>{if(key===paletteKey)setColors(palette())})
    f.onMessage(msg=>{
      if(msg.kind==='error'){
        resetting.current=false;pending.current={}
        status(msg.message);send('poll')
      }else if(msg.kind==='opened'){
        resetting.current=true;send('poll')
      }else if(msg.kind==='saved')status('Patch saved.')
      else if(msg.kind==='state'){
        const old=last.current
        const fresh=!old||resetting.current||old.name!==msg.name||old.file!==msg.file&&msg.file!==null&&old.dirty===false
        resetting.current=false
        if(msg.notice&&old?.notice!==msg.notice)status(msg.notice)
        if(old?.dirty&&!msg.dirty&&msg.file&&!fresh&&!msg.canRedo)status('Patch saved.')
        const nodes=project(msg.nodes)
        const next={...old,...msg,nodes,projected:nodes!==msg.nodes}
        if(fresh){
          pending.current={}
          setTick(silent)
          reset(mainSequence(nodes)?.id,defaultFolds(nodes))
        }
        last.current=next
        setPatch({...next,nodes:nodes.map(n=>Object.hasOwn(pending.current,n.id)?
          {...n,params:{...n.params,...pending.current[n.id]}}:n)})
      }else if(msg.kind==='tick'){
        setTick(t=>({...msg,steps:{...t.steps,...msg.steps}}))
      }
    })
    const begin=e=>{
      if(!drag.current&&e.button===0&&e.target.closest('.contents,.inspector')){
        drag.current=true;send('begin')
      }
    }
    // Register once for the lifetime of this embedded WebView. The plugin owns
    // the document, the audio engine and host automation. No web audio fallback.
    document.addEventListener('pointerdown',begin,true)
    for(const type of ['pointerup','pointercancel','blur','pagehide'])window.addEventListener(type,end)
    send('hello')
    let lastTime=0
    const interval=setInterval(()=>{
      // Some AU hosts report a visible child view as occluded. Keep the
      // document synchronized there, at a slower rate than the live meters.
      if(document.hidden&&performance.now()-lastTime<240)return
      lastTime=performance.now()
      if(!last.current)return send('hello')
      // Flush local feedback on the first poll ordered after those commands.
      pending.current={}
      send('poll',{revision:last.current.revision})
    },50)
    return ()=>{clearInterval(interval);end()}
  },[])
  const playing=f?.params.run.value>=.5
  return {patch,tick,command,change,chooseFile,playing,play:()=>f.edit('run',playing?0:1),
    host:f?.params,colors,recolor:pair=>{setColors(pair);f.settings.set(paletteKey,pair)},message,status}
}
