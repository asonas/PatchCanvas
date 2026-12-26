import {CaretDownIcon} from '@phosphor-icons/react'

function display(value,unit) {
  if(unit==='s'&&value<1)return +(value*1000).toPrecision(4)+' ms'
  return +value.toPrecision(4)+(unit?' '+unit:'')
}

function Field({param,value,update}) {
  const {name,choices,min,max,step,unit,log}=param
  if(choices?.length)return <label className="pg-choice">
    <span>{name}</span>
    <select aria-label={name} value={value} onChange={e=>update(+e.target.value)}>
      {choices.map((v,i)=><option key={v} value={i}>
        {v==='saw'?'Sawtooth':v.charAt(0).toUpperCase()+v.slice(1)}
      </option>)}
    </select>
    <CaretDownIcon weight="fill" size={17} aria-hidden="true"/>
  </label>
  const text=display(value,unit)
  const position=log?Math.log(value/min)/Math.log(max/min):(value-min)/(max-min)
  function setPosition(e) {
    const t=+e.target.value
    const raw=log?min*(max/min)**t:min+t*(max-min)
    update(step>0?min+Math.round((raw-min)/step)*step:+raw.toPrecision(4))
  }
  return <label className="pg-fader">
    <span>{name}</span><span>{text}</span>
    <input type="range" min="0" max="1" step={step>0?step/(max-min):.001}
      aria-label={name} aria-valuetext={text} value={position} onChange={setPosition}/>
  </label>
}

export function Generic({info:{spec,node,change},children}) {
  return <div className={'pg-bank'+(children?' pg-bank-trace':'')}>
    {children}
    {spec.params.map(param=><Field key={param.key} param={param} value={node.params[param.key]??param.default}
      update={v=>change({[param.key]:v})}/>)}
  </div>
}
