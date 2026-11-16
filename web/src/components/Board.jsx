import Unit from './Unit.jsx'

export default function Board({ board, cards, legalTiles, onTileClick }) {
  const tiles = []
  for (let row = 0; row < board.length; row++) {
    for (let col = 0; col < board[row].length; col++) {
      const unit = board[row][col]
      const isLegal = legalTiles.some(tile => tile.row === row && tile.col === col)
      tiles.push(
        <button
          key={`${row}-${col}`}
          className={isLegal ? 'tile legal' : 'tile'}
          onClick={() => onTileClick(row, col, unit)}
          aria-label={`Tile ${row}, ${col}`}
        >
          {unit !== null && <Unit unit={unit} card={cards[unit.card_id]} />}
        </button>
      )
    }
  }
  return (
    <div className="board-area">
      <div className="board">{tiles}</div>
    </div>
  )
}
