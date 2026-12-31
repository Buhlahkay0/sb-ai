function playerName(player, mode) {
  if (mode === 'human_vs_ai') {
    return player === 0 ? 'You' : 'AI'
  }
  return `Player ${player + 1}`
}

function possessive(player, mode) {
  if (mode === 'human_vs_ai') {
    return player === 0 ? 'Your' : "AI's"
  }
  return `Player ${player + 1}'s`
}

function lowerPossessive(player, mode) {
  const word = possessive(player, mode)
  return word === 'Your' ? 'your' : word
}

// "You play" but "AI plays"
function verb(word, player, mode) {
  return playerName(player, mode) === 'You' ? word : word + 's'
}

const LOST_STATUS = {
  vitalize: 'is no longer vitalized',
  poison: 'is no longer poisoned',
  freeze: 'thaws',
  confuse: 'is no longer confused',
  disable: 'gets its ability back',
}

// Units can also be pushed, fly or teleport, so they don't always go forward
function moveDirection(event) {
  const rows = event.to[0] - event.from[0]
  if (event.from[1] !== event.to[1]) {
    return rows === 0 ? 'sideways' : 'to another tile'
  }
  const forward = event.player === 0 ? rows < 0 : rows > 0
  return forward ? 'forward' : 'back'
}

export function eventText(event, cards, mode) {
  const who = playerName(event.player, mode)
  const whose = possessive(event.player, mode)
  let card = ''
  if (event.card_id) {
    card = cards[event.card_id].name
  }

  switch (event.kind) {
    case 'turn_start':
      return `${whose} turn`
    case 'end_turn':
      return `${who} ${verb('end', event.player, mode)} the turn`
    case 'place':
      return `${who} ${verb('play', event.player, mode)} ${card}`
    case 'move':
      return `${whose} ${card} moves ${moveDirection(event)}`
    case 'attack': {
      const target = cards[event.target_card_id].name
      // A confused unit can attack its own side
      const { owner } = event.board.flat().find(unit => unit !== null && unit.id === event.target)
      return `${whose} ${card} attacks ${lowerPossessive(owner, mode)} ${target}`
    }
    case 'die':
      return `${whose} ${card} dies`
    case 'base_hit':
      return `${whose} ${card} hits ${lowerPossessive(event.target_player, mode)} base for ${event.damage}`
    case 'cast':
      return `${who} ${verb('cast', event.player, mode)} ${card}`
    case 'damage':
      return `${whose} ${card} takes ${event.amount} damage`
    case 'destroy':
      return `${whose} ${card} is destroyed`
    case 'strengthen':
      return `${whose} ${card} gains ${event.amount} strength`
    case 'lose_strength':
      return `${whose} ${card} loses ${event.amount} strength`
    case 'poison':
      return `${whose} ${card} is poisoned`
    case 'freeze':
      return `${whose} ${card} is frozen`
    case 'confuse':
      return `${whose} ${card} is confused`
    case 'lose_status':
      return `${whose} ${card} ${LOST_STATUS[event.status]}`
    case 'vitalize':
      return `${whose} ${card} is vitalized`
    case 'spawn':
      return `${whose} ${card} spawns`
    case 'speed':
      return `${whose} ${card} gains ${event.amount} speed`
    case 'disable':
      return `${whose} ${card} loses its ability`
    case 'base_damage':
      return `${possessive(event.target_player, mode)} base takes ${event.amount} damage`
    case 'base_strengthen':
      return `${whose} base gains ${event.amount} health`
    case 'gain_mana':
      return `${who} ${verb('gain', event.player, mode)} ${event.amount} mana`
    case 'lose_mana':
      return `${who} ${verb('lose', event.player, mode)} ${event.amount} mana`
    case 'cycle':
      return `${who} ${verb('cycle', event.player, mode)} ${card || 'a card'}`
    case 'discard':
      return `${who} ${verb('discard', event.player, mode)} ${card || 'a card'}`
    case 'game_over':
      return who === 'You' ? 'You win!' : `${who} wins!`
    default:
      return event.kind
  }
}
