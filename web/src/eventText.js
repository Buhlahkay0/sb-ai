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

export function eventText(event, cards, mode) {
  const who = playerName(event.player, mode)
  const whose = possessive(event.player, mode)
  const other = event.player === 0 ? 1 : 0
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
    case 'move': {
      const direction = event.from[1] === event.to[1] ? 'forward' : 'sideways'
      return `${whose} ${card} moves ${direction}`
    }
    case 'attack': {
      const target = cards[event.target_card_id].name
      return `${whose} ${card} attacks ${lowerPossessive(other, mode)} ${target}`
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
    case 'cycle':
      return `${who} ${verb('cycle', event.player, mode)} ${card || 'a card'}`
    case 'game_over':
      return who === 'You' ? 'You win!' : `${who} wins!`
    default:
      return event.kind
  }
}
