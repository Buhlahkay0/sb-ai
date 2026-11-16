export default function Hand({ hand, cards, actions, selectedIndex, disabled, onSelect, onCycle }) {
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
            <button className="card-body" disabled={disabled || !playable} onClick={() => onSelect(index)}>
              <span className="card-cost">{card.cost}</span>
              <span className="card-name">{card.name}</span>
              <span className="card-type">{card.unit_type}</span>
              <span className="card-stats">
                <span>Strength {card.strength}</span>
                <span>Move {card.movement}</span>
              </span>
            </button>
            <button className="cycle" disabled={disabled || !cyclable} onClick={() => onCycle(cardId)}>
              Cycle
            </button>
          </div>
        )
      })}
    </div>
  )
}
