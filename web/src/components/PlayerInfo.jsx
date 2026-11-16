export default function PlayerInfo({ name, player, maxHealth, active, side }) {
  return (
    <div className={`player-info ${side}${active ? ' active' : ''}`}>
      <span className="player-name">{name}</span>
      <span className="health">Base {player.base_health} / {maxHealth}</span>
      <span className="mana">Mana {player.mana} / {player.max_mana}</span>
      <span className="hand-size">{player.hand_size} cards</span>
    </div>
  )
}
