function typeLabel(card) {
  // Structures show the first word of their name, like "Fort"
  if (card.card_type === 'structure') {
    return card.name.split(' ')[0]
  }
  if (Array.isArray(card.unit_type)) {
    return card.unit_type.join(' ')
  }
  return card.unit_type || card.name
}

// A small plus sign in a corner for vitalized units
function VitalityMark({ x, y }) {
  return (
    <g className="vitality-mark">
      <circle cx={x} cy={y} r="9" />
      <text x={x} y={y + 4}>+</text>
    </g>
  )
}

export default function Unit({ unit, card }) {
  const label = typeLabel(card)
  const side = unit.owner === 0 ? 'friendly' : 'enemy'
  let description = `${label}, strength ${unit.strength}`
  if (unit.vitalized) {
    description += ', vitalized'
  }

  if (card.card_type === 'structure') {
    return (
      <svg className={`unit ${side}`} viewBox="0 0 100 100" role="img" aria-label={description}>
        <rect x="12" y="14" width="76" height="72" rx="8" />
        <text className="unit-strength" x="50" y="56">{unit.strength}</text>
        <text className="unit-type" x="50" y="76">{label}</text>
      </svg>
    )
  }

  if (unit.owner === 0) {
    return (
      <svg className="unit friendly" viewBox="0 0 100 100" role="img" aria-label={description}>
        <polygon points="50,8 94,90 6,90" />
        <text className="unit-strength" x="50" y="66">{unit.strength}</text>
        <text className="unit-type" x="50" y="83">{label}</text>
        {unit.vitalized && <VitalityMark x={84} y={18} />}
      </svg>
    )
  }

  return (
    <svg className="unit enemy" viewBox="0 0 100 100" role="img" aria-label={description}>
      <polygon points="6,10 94,10 50,92" />
      <text className="unit-type" x="50" y="27">{label}</text>
      <text className="unit-strength" x="50" y="54">{unit.strength}</text>
      {unit.vitalized && <VitalityMark x={84} y={82} />}
    </svg>
  )
}
