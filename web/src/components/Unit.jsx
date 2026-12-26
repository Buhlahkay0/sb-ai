function typeLabel(card) {
  // Structures show the first word of their name, like "Fort", or "Hearth" for The Hearth
  if (card.card_type === 'structure') {
    return card.name.replace('The ', '').split(' ')[0]
  }
  return card.unit_type.join(' ')
}

// The \uFE0E after a symbol keeps it plain text instead of an emoji
const STATUSES = [
  { name: 'vitalized', symbol: '+' },
  { name: 'poisoned', symbol: '−' },
  { name: 'frozen', symbol: '❄\uFE0E' },
  { name: 'confused', symbol: '?' },
]

// Abilities a unit can still use on the board
const TRIGGERS = {
  death: { symbol: '☠\uFE0E', words: 'on death ability' },
  turn_start: { symbol: '↻\uFE0E', words: 'start of turn ability' },
  survive: { symbol: '⚔\uFE0E', words: 'after surviving damage ability' },
  before_move: { symbol: '»', words: 'before moving ability' },
  before_attack: { symbol: '!', words: 'before attacking ability' },
  after_attack: { symbol: '★\uFE0E', words: 'after attacking ability' },
  disabled: { symbol: '⊘\uFE0E', words: 'ability disabled' },
}

// A small circle with a symbol in it
function Mark({ name, symbol, x, y }) {
  return (
    <g className={`mark ${name}`}>
      <circle cx={x} cy={y} r="9" />
      <text x={x} y={y + 4}>{symbol}</text>
    </g>
  )
}

// Statuses go on the right side of a unit, and its ability on the left. A disabled unit shows the disabled mark there.
// The first mark goes at y, and each one after that is step further along.
function Marks({ statuses, trigger, y, step }) {
  return (
    <>
      {trigger && <Mark name={trigger} symbol={TRIGGERS[trigger].symbol} x={16} y={y} />}
      {statuses.map((status, index) => (
        <Mark key={status.name} name={status.name} symbol={status.symbol} x={84} y={y + index * step} />
      ))}
    </>
  )
}

export default function Unit({ unit, card }) {
  const label = typeLabel(card)
  const side = unit.owner === 0 ? 'friendly' : 'enemy'
  // Some units have three types, like Dragon Ancient Hero
  const typeClass = label.length > 13 ? 'unit-type long' : 'unit-type'
  let trigger = TRIGGERS[card.trigger] ? card.trigger : null
  if (unit.disabled) {
    trigger = 'disabled'
  }
  let description = `${label}, strength ${unit.strength}`
  const statuses = STATUSES.filter(status => unit[status.name])
  for (const status of statuses) {
    description += ', ' + status.name
  }
  if (trigger) {
    description += ', ' + TRIGGERS[trigger].words
  }

  if (card.card_type === 'structure') {
    return (
      <svg className={`unit ${side}`} viewBox="0 0 100 100" role="img" aria-label={description}>
        <rect x="12" y="14" width="76" height="72" rx="8" />
        <text className="unit-strength" x="50" y="56">{unit.strength}</text>
        <text className={typeClass} x="50" y="76">{label}</text>
        <Marks statuses={statuses} trigger={trigger} y={18} step={21} />
      </svg>
    )
  }

  if (unit.owner === 0) {
    return (
      <svg className="unit friendly" viewBox="0 0 100 100" role="img" aria-label={description}>
        <polygon points="50,8 94,90 6,90" />
        <text className="unit-strength" x="50" y="66">{unit.strength}</text>
        <text className={typeClass} x="50" y="83">{label}</text>
        <Marks statuses={statuses} trigger={trigger} y={18} step={21} />
      </svg>
    )
  }

  return (
    <svg className="unit enemy" viewBox="0 0 100 100" role="img" aria-label={description}>
      <polygon points="6,10 94,10 50,92" />
      <text className={typeClass} x="50" y="27">{label}</text>
      <text className="unit-strength" x="50" y="54">{unit.strength}</text>
      <Marks statuses={statuses} trigger={trigger} y={82} step={-21} />
    </svg>
  )
}
