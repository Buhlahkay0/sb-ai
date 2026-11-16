import { useEffect, useState } from 'react'
import { createGame, sendAction, stepGame } from './api.js'
import Board from './components/Board.jsx'
import CardDetails from './components/CardDetails.jsx'
import Hand from './components/Hand.jsx'
import MoveLog from './components/MoveLog.jsx'
import PlayerInfo from './components/PlayerInfo.jsx'
import SpectateControls from './components/SpectateControls.jsx'

export default function App() {
  const [game, setGame] = useState(null)
  const [log, setLog] = useState([])
  const [selectedIndex, setSelectedIndex] = useState(null)
  const [inspectedUnit, setInspectedUnit] = useState(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [playing, setPlaying] = useState(false)
  const [speed, setSpeed] = useState(600)

  async function startGame(mode) {
    setError('')
    try {
      const data = await createGame(mode)
      setGame(data)
      setLog(data.log)
      setSelectedIndex(null)
      setInspectedUnit(null)
      setPlaying(false)
    } catch (err) {
      setError('Could not reach the game server. Is server.py running?')
    }
  }

  function showResult(data) {
    setGame(data)
    setLog(current => current.concat(data.log))
  }

  async function act(action) {
    setBusy(true)
    setError('')
    try {
      showResult(await sendAction(game.game_id, action))
      setSelectedIndex(null)
    } catch (err) {
      setError(err.message)
    }
    setBusy(false)
  }

  async function step() {
    showResult(await stepGame(game.game_id))
  }

  useEffect(() => {
    if (!playing || game === null || game.state.winner !== null) {
      return
    }
    const timer = setTimeout(step, speed)
    return () => clearTimeout(timer)
  }, [playing, game, speed])

  if (game === null) {
    return (
      <div className="menu">
        <h1>SB-AI</h1>
        <p>A small board game engine with an AI opponent.</p>
        <div className="menu-buttons">
          <button className="primary" onClick={() => startGame('human_vs_ai')}>Play vs AI</button>
          <button onClick={() => startGame('ai_vs_ai')}>Watch AI vs AI</button>
        </div>
        {error && <p className="error">{error}</p>}
      </div>
    )
  }

  const state = game.state
  const humanMode = game.mode === 'human_vs_ai'
  const myTurn = humanMode && state.current_player === 0 && state.winner === null
  const actions = state.legal_actions

  let selectedCard = null
  if (selectedIndex !== null) {
    selectedCard = state.players[0].hand[selectedIndex]
  }

  const legalTiles = []
  for (const action of actions) {
    if (action.kind === 'play' && action.card_id === selectedCard) {
      legalTiles.push(action)
    }
  }

  function playerName(index) {
    if (humanMode) {
      return index === 0 ? 'You' : 'AI'
    }
    return `Player ${index + 1}`
  }

  function selectCard(index) {
    setSelectedIndex(selectedIndex === index ? null : index)
  }

  function clickTile(row, col, unit) {
    const isLegal = legalTiles.some(tile => tile.row === row && tile.col === col)
    if (isLegal) {
      act({ kind: 'play', card_id: selectedCard, row: row, col: col })
    } else if (unit !== null) {
      setInspectedUnit(unit)
    } else {
      setSelectedIndex(null)
    }
  }

  let status = `${playerName(state.current_player)} to move`
  if (humanMode) {
    status = myTurn ? 'Your turn' : "AI's turn"
  }
  if (state.winner !== null) {
    status = 'Game over'
  }

  return (
    <div className="app">
      <header>
        <h1>SB-AI</h1>
        <span className="status">Turn {state.turn} · {status}</span>
        <button onClick={() => setGame(null)}>New game</button>
      </header>

      <main>
        <section className="play-area">
          {state.winner !== null && (
            <div className="winner">
              {humanMode && state.winner === 0 ? 'You win!' : `${playerName(state.winner)} wins`}
            </div>
          )}

          <PlayerInfo
            name={playerName(1)}
            player={state.players[1]}
            maxHealth={state.max_base_health}
            active={state.current_player === 1}
            side="enemy"
          />
          <Board board={state.board} cards={state.cards} legalTiles={legalTiles} onTileClick={clickTile} />
          <PlayerInfo
            name={playerName(0)}
            player={state.players[0]}
            maxHealth={state.max_base_health}
            active={state.current_player === 0}
            side="friendly"
          />

          {humanMode && (
            <>
              <Hand
                hand={state.players[0].hand}
                cards={state.cards}
                actions={actions}
                selectedIndex={selectedIndex}
                disabled={!myTurn || busy}
                onSelect={selectCard}
                onCycle={cardId => act({ kind: 'cycle', card_id: cardId })}
              />
              <div className="turn-controls">
                <span className="hint">
                  {selectedCard ? 'Pick a highlighted tile' : 'Pick a card, or click a unit to inspect it'}
                </span>
                <button className="primary" disabled={!myTurn || busy} onClick={() => act({ kind: 'end_turn' })}>
                  End turn
                </button>
              </div>
            </>
          )}

          {!humanMode && (
            <SpectateControls
              playing={playing}
              speed={speed}
              finished={state.winner !== null}
              onToggle={() => setPlaying(!playing)}
              onStep={step}
              onSpeedChange={setSpeed}
            />
          )}

          {error && <p className="error">{error}</p>}
        </section>

        <MoveLog log={log} playerName={playerName} seed={game.seed} />
      </main>

      {inspectedUnit !== null && (
        <CardDetails
          card={state.cards[inspectedUnit.card_id]}
          unit={inspectedUnit}
          ownerName={playerName(inspectedUnit.owner)}
          onClose={() => setInspectedUnit(null)}
        />
      )}
    </div>
  )
}
