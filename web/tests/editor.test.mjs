import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync,readdirSync} from 'node:fs'
import {anchors,connection,fit,portID,project} from '../src/layout.js'
import {sequence,sequenceEdit,shape} from '../src/modules.js'
import {modes,pitches,rows,setLength,retune} from '../src/notes.js'

function steps(params={}) {
  const n={kind:'sequencer',params:{steps:8,root_note:33,scale_mode:0,...params}}
  return {n,edit:patch=>Object.assign(n.params,sequenceEdit(n,patch))}
}

test('extending a pattern copies once, retaining rests and hidden edits',()=>{
  const {n,edit}=steps({step_2:7,step_3:12,rest_mask:4})
  edit(setLength(sequence(n),16))
  assert.deepEqual(sequence(n).values,[0,7,null,0,0,0,0,0,0,7,null,0,0,0,0,0])
  const values=sequence(n).values
  values[12]=5
  edit({values})
  edit(setLength(sequence(n),8))
  edit(setLength(sequence(n),16))
  assert.equal(sequence(n).values[12],5)
  assert.equal(n.params.step_3,12)
  assert.equal(sequence(n).values[10],null)
})

test('all lengths from 1 to 16 can be expanded and shortened',()=>{
  for(let count=1;count<=16;count++){
    const {n,edit}=steps({steps:count,step_1:5})
    edit(setLength(sequence(n),16))
    assert.equal(n.params.steps,16)
    edit(setLength(sequence(n),8))
    assert.equal(sequence(n).values[0],5)
    assert.equal(sequence(n).values.length,8)
  }
})

test('tuning respects the Rust range, rest mask and out-of-scale notes',()=>{
  const {n,edit}=steps({step_1:-36,rest_mask:8,step_2:7})
  edit(retune(sequence(n),35,'dorian'))
  assert.deepEqual(sequence(n).values.slice(0,4),[-36,9,2,null])
  assert.ok(rows(sequence(n)).includes(-36))
  for(const mode of Object.keys(modes)){
    for(let root=12;root<=59;root++){
      assert.ok(pitches({root,mode}).every(p=>p>=-36&&p<=38))
    }
  }
})

test('port keys disambiguate multiple inputs and permit patching in either direction',()=>{
  const [a,b,c]=anchors([{id:'osc',kind:'oscillator'},{id:'out',kind:'output'}],{
    oscillator:{inputs:[],outputs:[{key:'out'}]},
    output:{inputs:[{key:'left'},{key:'right'}],outputs:[]}
  })
  assert.notEqual(portID(b),portID(c))
  assert.equal(connection(b,c),null)
  assert.deepEqual(connection(c,a),{from:'osc',out:'out',to:'out',in:'right'})
  assert.deepEqual(connection(c,a),connection(a,c))
})

test('custom positions are stable and never rewritten on open',()=>{
  const nodes=[{id:'a',kind:'filter',x:32,y:17},{id:'b',kind:'drive',x:541,y:40}]
  assert.equal(project(nodes),nodes)
})

const dir=new URL('../../patches/',import.meta.url)
for(const file of readdirSync(dir).filter(f=>f.endsWith('.patch'))){
  test(file+' windows fit without overlap',()=>{
    const text=readFileSync(new URL(file,dir),'utf8')
    const modules=text.split('[modules.').slice(1).map(m=>({
      id:m.split(']')[0],kind:m.match(/type = "([^"]+)"/)[1],
      ...Object.fromEntries(['x','y'].map((key,i)=>[key,+m.match(/at = \[(-?\d+), (-?\d+)\]/)[1+i]]))
    }))
    assert.ok(modules.length)
    const windows=project(modules)
    const cam=fit(windows,900,560,.74)
    for(const a of windows){
      const {w,h}=shape(a)
      assert.ok((Math.abs(a.x+w/2-cam.x)+w/2)*cam.s<450)
      assert.ok((Math.abs(a.y+h/2-cam.y)+h/2)*cam.s<200)
      for(const b of windows){
        if(a===b)continue
        assert.ok(a.x+w<=b.x||a.y+h<=b.y||b.x+shape(b).w<=a.x||b.y+shape(b).h<=a.y,
          a.id+' overlaps '+b.id)
      }
    }
  })
}
