import { Fragment } from 'react'
import { cardTypeText } from './Hand.jsx'

const STATUSES = [
  { name: 'vitalized', label: 'Vitalized', meaning: 'Gains 1 strength before each move' },
  { name: 'poisoned', label: 'Poisoned', meaning: 'Takes 1 damage before each move' },
  { name: 'frozen', label: 'Frozen', meaning: "Misses its next move and can't use its ability" },
  { name: 'confused', label: 'Confused', meaning: 'Its next step goes sideways' },
  { name: 'disabled', label: 'Disabled', meaning: "Its ability won't trigger" },
]

// For a card in the hand, or for a unit on the board when unit and ownerName are given
export default function CardDetails({ card, unit, ownerName, onClose }) {
  return (
    <div className="overlay" onClick={onClose}>
      <div className="details" onClick={event => event.stopPropagation()}>
        <div className="details-header">
          {!card.token && <span className="card-cost">{card.cost}</span>}
          <h2>{card.name}</h2>
        </div>
        <p className="details-type">
          {cardTypeText(card)}
          {card.level !== null && `, level ${card.level}`}
        </p>
        <dl>
          {/* Tokens have no strength of their own: the card that spawned them chose it */}
          {!card.token && card.card_type !== 'spell' && (
            <>
              <dt>Card strength</dt>
              <dd>{card.strength}</dd>
            </>
          )}
          {unit && (
            <>
              <dt>Strength now</dt>
              <dd>{unit.strength}</dd>
            </>
          )}
          {card.card_type === 'unit' && !card.token && (
            <>
              <dt>Movement</dt>
              <dd>{card.movement}</dd>
            </>
          )}
          {unit && STATUSES.filter(status => unit[status.name]).map(status => (
            <Fragment key={status.name}>
              <dt>{status.label}</dt>
              <dd>{status.meaning}</dd>
            </Fragment>
          ))}
          {unit && (
            <>
              <dt>Owner</dt>
              <dd>{ownerName}</dd>
            </>
          )}
        </dl>
        <p className="ability">{card.ability || 'No ability'}</p>
        <button onClick={onClose}>Close</button>
      </div>
    </div>
  )
}
