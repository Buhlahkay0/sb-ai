export default function PlayerInfo({ name, player, health, maxHealth, active, hit, side }) {
  let className = `player-info ${side}`
  if (active) {
    className += ' active'
  }

  return (
    <div className={className}>
      <span className="player-name">{name}</span>
      <span key={hit ? 'hit' : 'calm'} className={hit ? 'health hit' : 'health'}>
        Base {health} / {maxHealth}
      </span>
      <span className="mana">Mana {player.mana} / {player.max_mana}</span>
      <span className="hand-size">{player.hand_size} cards</span>
    </div>
  )
}
