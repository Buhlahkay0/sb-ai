import Unit from './Unit.jsx'

// Which way an attacking unit lunges: -1, 0 or 1 for rows and columns
function lungeDirection(event) {
  if (event.kind === 'attack') {
    return [event.to[0] - event.from[0], event.to[1] - event.from[1]]
  }
  // A base hit lunges off the board toward the enemy base
  return [event.player === 0 ? -1 : 1, 0]
}

export default function Board({ board, frontlines, cards, event, eventNumber, legalTiles, onTileClick }) {
  const tiles = []
  const units = []

  for (let row = 0; row < board.length; row++) {
    for (let col = 0; col < board[row].length; col++) {
      const unit = board[row][col]
      const isLegal = legalTiles.some(tile => tile.row === row && tile.col === col)
      let tileClass = isLegal ? 'tile legal' : 'tile'
      // Outline the tile a spell was just cast on
      if (event !== null && event.kind === 'cast' && event.at !== null && event.at[0] === row && event.at[1] === col) {
        tileClass += ' targeted'
      }
      tiles.push(
        <button
          key={`${row}-${col}`}
          className={tileClass}
          onClick={() => onTileClick(row, col, unit)}
          aria-label={`Tile ${row}, ${col}`}
        />
      )
      if (unit !== null) {
        units.push({ unit: unit, row: row, col: col })
      }
    }
  }

  // A unit that just died is no longer on the board, so draw it one last time while it fades out
  if (event !== null && event.kind === 'die') {
    const ghost = { id: `ghost-${event.unit}`, owner: event.player, card_id: event.card_id, strength: event.strength }
    units.push({ unit: ghost, row: event.at[0], col: event.at[1], dying: true })
  }

  return (
    <div className="board-area">
      <div className="board">
        {tiles}
        <div className="unit-layer">
          {/* Blue line: top edge of your front row. Red line: bottom edge of the opponent's front row. */}
          <div className="frontline friendly" style={{ '--row': frontlines[0] }} />
          <div className="frontline enemy" style={{ '--row': frontlines[1] + 1 }} />
          {units.map(placed => {
            const unit = placed.unit
            let className = 'placed-unit'
            let lunge = null
            if (placed.dying) {
              className += ' dying'
            }
            if (event !== null && (event.kind === 'attack' || event.kind === 'base_hit') && event.unit === unit.id) {
              lunge = lungeDirection(event)
            }
            if (event !== null && event.kind === 'attack' && event.target === unit.id) {
              className += ' hit'
            }
            const hits = ['damage', 'destroy', 'lose_strength', 'disable', 'poison', 'freeze', 'confuse']
            if (event !== null && hits.includes(event.kind) && event.unit === unit.id) {
              className += ' hit'
            }
            const buffs = ['strengthen', 'vitalize', 'speed']
            if (event !== null && buffs.includes(event.kind) && event.unit === unit.id) {
              className += ' buffed'
            }

            return (
              <div
                key={unit.id}
                className={className}
                style={{ '--row': placed.row, '--col': placed.col }}
              >
                <div
                  key={lunge === null ? 'still' : `lunge-${eventNumber}`}
                  className={lunge === null ? 'unit-body' : 'unit-body lunge'}
                  style={lunge === null ? undefined : { '--dy': lunge[0], '--dx': lunge[1] }}
                >
                  <Unit unit={unit} card={cards[unit.card_id]} />
                </div>
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}
