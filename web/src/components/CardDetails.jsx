import { cardTypeText } from './Hand.jsx'

export default function CardDetails({ card, unit, ownerName, onClose }) {
  return (
    <div className="overlay" onClick={onClose}>
      <div className="details" onClick={event => event.stopPropagation()}>
        <div className="details-header">
          <span className="card-cost">{card.cost}</span>
          <h2>{card.name}</h2>
        </div>
        <p className="details-type">{cardTypeText(card)}</p>
        <dl>
          <dt>Card strength</dt>
          <dd>{card.strength}</dd>
          <dt>Strength now</dt>
          <dd>{unit.strength}</dd>
          {card.card_type === 'unit' && (
            <>
              <dt>Movement</dt>
              <dd>{card.movement}</dd>
            </>
          )}
          {unit.vitalized && (
            <>
              <dt>Vitalized</dt>
              <dd>Gains 1 strength before each move</dd>
            </>
          )}
          <dt>Owner</dt>
          <dd>{ownerName}</dd>
        </dl>
        <p className="ability">{card.ability || 'No ability'}</p>
        <button onClick={onClose}>Close</button>
      </div>
    </div>
  )
}
