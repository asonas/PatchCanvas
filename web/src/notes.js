// Zero detune is A1 (55 Hz) in the bass patch. The oscillator may be tuned separately.
export const baseNote = 33
export const keys = ['C','C♯','D','D♯','E','F','F♯','G','G♯','A','A♯','B']
export const modes = {
  minor: ['Natural Minor', [0,2,3,5,7,8,10,12]],
  major: ['Major', [0,2,4,5,7,9,11,12]],
  dorian: ['Dorian', [0,2,3,5,7,9,10,12]],
  mixolydian: ['Mixolydian', [0,2,4,5,7,9,10,12]],
  minorPent: ['Minor Pentatonic', [0,3,5,7,10,12]],
  majorPent: ['Major Pentatonic', [0,2,4,7,9,12]],
  chromatic: ['Chromatic', Array.from({length:13},(_,i)=>i)],
}
const flats = ['C','D♭','D','E♭','E','F','G♭','G','A♭','A','B♭','B']
const syllables={C:'Do',D:'Re',E:'Mi',F:'Fa',G:'Sol',A:'La',B:'Ti'}
const relativeMajor={major:0,minor:3,minorPent:3,majorPent:0,dorian:10,mixolydian:5}
export function noteName(midi,node){
  // Imported offsets may be fractional, or even below MIDI note zero.
  if(!Number.isInteger(midi))return (midi>baseNote?'+':'')+Number((midi-baseNote).toPrecision(5))+' st'
  const root=node?.root??midi
  const key=(root+(relativeMajor[node?.mode]??0)+12)%12
  const labels=[1,3,5,8,10].includes(key)?flats:keys
  const name=labels[(midi%12+12)%12]
  return (node?.solfege?syllables[name[0]]+name.slice(1):name)+(Math.floor(midi/12)-1)
}
export const pitches = node => modes[node.mode][1].map(step=>step+node.root-baseNote)

// Keep any notes outside the default octave in imported patterns visible and editable.
export function rows(node){
  const all = new Set(pitches(node))
  for(const value of node.values)if(value!==null)all.add(value)
  return [...all].sort((a,b)=>b-a)
}

export function setLength(node, count){
  if(node.values.length===count)return {}
  const full=node.values.concat(node.tail??[])
  if(count>8 && full.length===8)full.push(...full)
  return {values:full.slice(0,count)}
}

export function retune(node,root,mode){
  const oldNotes = pitches(node)
  const notes = pitches({root,mode})
  function convert(value){
    if(value===null)return null
    const degree=oldNotes.indexOf(value)
    if(degree<0)return value
    if(notes.length===oldNotes.length)return notes[degree]
    const dest=value+root-node.root
    return notes.reduce((a,b)=>Math.abs(b-dest)<Math.abs(a-dest)?b:a)
  }
  const tail=node.values.length===8?node.tail?.map(convert):null
  return {root,mode,values:node.values.map(convert),tail}
}
