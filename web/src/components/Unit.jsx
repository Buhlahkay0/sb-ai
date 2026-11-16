export default function Unit({ unit, card }) {
  const label = card.unit_type || card.name
  const description = `${label}, strength ${unit.strength}`

  if (unit.owner === 0) {
    return (
      <svg className="unit friendly" viewBox="0 0 100 100" role="img" aria-label={description}>
        <polygon points="50,8 94,90 6,90" />
        <text className="unit-strength" x="50" y="66">{unit.strength}</text>
        <text className="unit-type" x="50" y="83">{label}</text>
      </svg>
    )
  }

  return (
    <svg className="unit enemy" viewBox="0 0 100 100" role="img" aria-label={description}>
      <polygon points="6,10 94,10 50,92" />
      <text className="unit-type" x="50" y="27">{label}</text>
      <text className="unit-strength" x="50" y="54">{unit.strength}</text>
    </svg>
  )
}
