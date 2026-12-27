// Units show their unit type. Spells and structures show what kind of card they are.
export function cardTypeText(card) {
  if (card.card_type === 'unit') {
    return card.unit_type.join(' ')
  }
  return card.card_type === 'spell' ? 'Spell' : 'Structure'
}

function CardFace({ card }) {
  return (
    <>
      <span className="card-cost">{card.cost}</span>
      <span className="card-name">{card.name}</span>
      <span className="card-type">{cardTypeText(card)}</span>
      <span className="card-stats">
        {card.card_type !== 'spell' && <span>Strength {card.strength}</span>}
        {card.card_type === 'unit' && <span>Move {card.movement}</span>}
        {card.card_type === 'spell' && <span className="card-ability">{card.ability}</span>}
      </span>
    </>
  )
}

// An AI's hand when two AIs play. The cards can't be played, so clicking one shows its details.
export function WatchedHand({ hand, cards, onInspect }) {
  return (
    <div className="hand watched">
      {hand.map((cardId, index) => (
        <div key={index} className="card">
          <button className="card-body" onClick={() => onInspect(cardId)}>
            <CardFace card={cards[cardId]} />
          </button>
        </div>
      ))}
    </div>
  )
}

export default function Hand({ hand, cards, actions, selectedIndex, disabled, onSelect, onCycle, onInspect }) {
  return (
    <div className="hand">
      {hand.map((cardId, index) => {
        const card = cards[cardId]
        const playable = actions.some(action => action.kind === 'play' && action.card_id === cardId)
        const cyclable = actions.some(action => action.kind === 'cycle' && action.card_id === cardId)

        let className = 'card'
        if (selectedIndex === index) {
          className += ' selected'
        }

        return (
          <div key={index} className={className}>
            <button
              className="card-body"
              title={card.ability || 'No ability'}
              disabled={disabled || !playable}
              onClick={() => onSelect(index)}
            >
              <CardFace card={card} />
            </button>
            <div className="card-buttons">
              <button disabled={disabled || !cyclable} onClick={() => onCycle(cardId)}>Cycle</button>
              <button onClick={() => onInspect(cardId)}>Info</button>
            </div>
          </div>
        )
      })}
    </div>
  )
}
