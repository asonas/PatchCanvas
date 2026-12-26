import {baseNote, modes} from './notes.js'

// Body dimensions are in board coordinates. Folded windows keep the same width.
const sizes = {
  sequencer: ['Steps',464,424],
  oscillator: ['Oscillator',246,143],
  filter: ['Filter',482,370],
  drive: ['Drive',287,136],
  output: ['Output',288,137],
  adsr_envelope: ['Envelope',330,110],
  noise: ['Noise',288,138],
  midi_input: ['MIDI Input',288,90],
  macro: ['Macro',288,186],
  clock: ['Clock',288,138],
  lfo: ['LFO',288,234],
  scale: ['Scale',288,138],
  vca: ['VCA',288,90],
  mixer: ['Mixer',288,234],
  delay: ['Delay',288,186],
  reverb: ['Reverb',288,186],
}

export function shape(n) {
  const [title,w,h]=sizes[n.kind]
  return {title,w:w+4,h:n.collapsed?36:h+(n.kind==='filter'?40:36)}
}

const modeNames=Object.keys(modes)
export function sequence(n) {
  const p=n.params
  const count=p.steps??8
  const all=Array.from({length:16},(_,i)=>p.rest_mask & (1<<i)?null:(p['step_'+(i+1)]??0))
  // An old patch can contain inactive notes even without an initialization flag.
  const hasTail=count>8 || p.tail_initialized || all.slice(8).some(v=>v!==0)
  return {
    values:all.slice(0,count),
    root:p.root_note??baseNote,
    mode:modeNames[p.scale_mode]??modeNames[0],
    tail:count<16&&hasTail?all.slice(count):count<8?all.slice(count,8):null,
    solfege:!!p.solfege
  }
}

// A rest changes only its mask bit. Leave hidden and unedited step values intact.
export function sequenceEdit(n,edit) {
  const p=n.params
  const patch={}
  if(edit.root!==undefined && edit.root!==p.root_note)patch.root_note=edit.root
  if(edit.mode!==undefined && modeNames.indexOf(edit.mode)!==p.scale_mode)patch.scale_mode=modeNames.indexOf(edit.mode)
  if(edit.solfege!==undefined)patch.solfege=Number(edit.solfege)
  if(edit.values){
    const count=edit.values.length
    if(count!==p.steps){
      patch.steps=count
      if(count>8||p.steps>8)patch.tail_initialized=1
    }
    let mask=p.rest_mask??0
    const notes=edit.values.concat(edit.tail??[])
    notes.forEach((v,i)=>{
      const key='step_'+(i+1)
      if(v===null)mask|=1<<i
      else{
        mask&=~(1<<i)
        if(v!==(p[key]??0))patch[key]=v
      }
    })
    if(mask!==(p.rest_mask??0))patch.rest_mask=mask
  }
  return patch
}
