import React, { useId, useLayoutEffect, useRef, useState } from 'react'
import {XSquareIcon} from '@phosphor-icons/react'
import './palette.css'

const pairs = [
  ['#f1f5f9', '#1e293b', 'Snow and Slate'],
  ['#f3f0e5', '#34352e', 'Ivory and Charcoal'],
  ['#eff6f4', '#06463d', 'Mint and Forest'],
  ['#fcf1ef', '#70223b', 'Blush and Burgundy'],
  ['#10243b', '#ffe3a7', 'Navy and Butter'],
]

function luminance(hex) {
  return [0.2126, 0.7152, 0.0722].reduce((total, weight, i) => {
    const value = parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16) / 255
    return total + weight * (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4)
  }, 0)
}

function normalize(value) {
  const hex = value.trim().replace(/^#/, '')
  return /^[a-f0-9]{6}$/i.test(hex) ? '#' + hex.toLowerCase() : null
}

function ColorField({ label, value, update }) {
  const id = useId()
  const [draft, setDraft] = useState(null)
  const invalid = draft !== null && !normalize(draft)
  return (
    <div className="pc-palette-field">
      <label htmlFor={id}>{label}</label>
      <input type="color" aria-label={label + ' color'} value={value}
        onChange={event => update(event.target.value)} />
      <input type="text" id={id} aria-label={label + ' hex value'} aria-invalid={invalid}
        aria-describedby={invalid ? id + '-error' : undefined}
        value={draft ?? value.toUpperCase()} autoComplete="off" spellCheck={false}
        onFocus={event => event.target.select()}
        onChange={event => {
          const raw = event.target.value
          setDraft(raw)
          const hex = normalize(raw)
          if (hex) update(hex)
        }}
        onBlur={() => setDraft(null)}
        onKeyDown={event => {
          if (event.key === 'Enter' && !event.nativeEvent.isComposing && !invalid) event.currentTarget.blur()
        }} />
      {invalid && <small id={id + '-error'}>Enter six hex digits, such as #1E293B.</small>}
    </div>
  )
}

export function Palette({ paper, ink, onChange, onClose }) {
  const dialog = useRef(null)
  const titleId = useId()
  const [a, b] = [luminance(paper), luminance(ink)]
  const contrast = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)

  useLayoutEffect(() => {
    const node = dialog.current
    const trigger = document.querySelector('[data-palette-trigger]')
    function align() {
      if (!trigger) return
      const bounds = trigger.getBoundingClientRect()
      const top = Math.max(8, Math.min(bounds.bottom + 10, window.innerHeight - 245))
      const right = Math.max(10, Math.min(window.innerWidth - bounds.right, window.innerWidth - node.offsetWidth - 10))
      node.style.setProperty('--pc-palette-top', top + 'px')
      node.style.right = right + 'px'
    }
    node.showModal()
    align()
    window.addEventListener('resize', align)
    return () => {
      window.removeEventListener('resize', align)
      node.close()
    }
  }, [])

  return (
    <dialog ref={dialog} className="pc-palette" aria-labelledby={titleId}
      style={contrast>=4.5?{'--pc-palette-paper':paper,'--pc-palette-ink':ink}:undefined}
      onCancel={event => { event.preventDefault(); onClose() }}
      onKeyDown={event => event.stopPropagation()}
      onPointerDown={event => event.stopPropagation()}
      onClick={event => {
        event.stopPropagation()
        if (event.target !== event.currentTarget) return
        const r = event.currentTarget.getBoundingClientRect()
        if (event.clientX < r.left || event.clientX > r.right || event.clientY < r.top || event.clientY > r.bottom) onClose()
      }}>
      <div className="pc-palette-bar">
        <button type="button" aria-label="Close" onClick={onClose}>
          <XSquareIcon size={22} aria-hidden="true"/>
        </button>
        <h2 id={titleId}>Colors</h2>
      </div>
      <div className="pc-palette-body">
        <div className="pc-palette-samples" role="group" aria-label="Color presets">
          {pairs.map(([p, i, label]) => (
            <button type="button" key={label} title={label} aria-label={label}
              aria-pressed={paper.toLowerCase() === p && ink.toLowerCase() === i}
              style={{ '--sample-paper': p, '--sample-ink': i }}
              onClick={() => onChange({ paper: p, ink: i })} />
          ))}
        </div>
        <ColorField label="Paper" value={paper} update={value => onChange({ paper: value, ink })} />
        <ColorField label="Ink" value={ink} update={value => onChange({ paper, ink: value })} />
        <div className="pc-palette-ratio">
          <span>Contrast ratio</span>
          <output aria-label="Contrast ratio">{contrast.toFixed(2)} : 1</output>
        </div>
        <div className="pc-palette-actions">
          <button type="button" onClick={() => onChange({ paper: ink, ink: paper })}>Swap colors</button>
          <button type="button" onClick={() => onChange({ paper: pairs[0][0], ink: pairs[0][1] })}>Reset colors</button>
        </div>
      </div>
    </dialog>
  )
}
