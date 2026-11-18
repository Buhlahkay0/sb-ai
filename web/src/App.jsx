import { useEffect, useState } from 'react'
import { createGame, sendAction, stepGame } from './api.js'
import Board from './components/Board.jsx'
import CardDetails from './components/CardDetails.jsx'
import Hand from './components/Hand.jsx'
import MoveLog from './components/MoveLog.jsx'
import PlayerInfo from './components/PlayerInfo.jsx'
import SpectateControls from './components/SpectateControls.jsx'
import { eventText } from './eventText.js'

const HUMAN_EVENT_DELAY = 400

export default function App() {
  const [game, setGame] = useState(null)
  const [log, setLog] = useState([])
  const [selectedIndex, setSelectedIndex] = useState(null)
  const [inspectedUnit, setInspectedUnit] = useState(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [playing, setPlaying] = useState(false)
  const [speed, setSpeed] = useState(450)

  // Events from the server wait in the queue and are shown one at a time.
  // While they play, `game` still holds the old state and `nextGame` holds the server's new state.
  const [queue, setQueue] = useState([])
  const [shownEvent, setShownEvent] = useState(null)
  const [eventNumber, setEventNumber] = useState(0)
  const [nextGame, setNextGame] = useState(null)
  const [turnPlayer, setTurnPlayer] = useState(null)

  const animating = queue.length > 0 || shownEvent !== null
  const humanMode = game !== null && game.mode === 'human_vs_ai'

  function showEvent(event, data) {
    const entry = { player: event.player, kind: event.kind, text: eventText(event, data.state.cards, data.mode) }
    setShownEvent(event)
    setEventNumber(number => number + 1)
    if (event.kind === 'turn_start') {
      setTurnPlayer(event.player)
    }
    setLog(current => current.concat(entry))
  }

  // Show the first event right away so the board never jumps ahead to the final state
  function startPlayback(data) {
    if (data.events.length === 0) {
      setGame(data)
      return
    }
    setNextGame(data)
    setTurnPlayer(data.events[0].player)
    showEvent(data.events[0], data)
    setQueue(data.events.slice(1))
  }

  function finishPlayback() {
    if (nextGame !== null) {
      setGame(nextGame)
    }
    setNextGame(null)
    setTurnPlayer(null)
    setShownEvent(null)
  }

  function showNextEvent() {
    if (queue.length > 0) {
      showEvent(queue[0], nextGame)
      setQueue(queue.slice(1))
    } else {
      finishPlayback()
    }
  }

  function skipAnimation() {
    const entries = queue.map(event => ({
      player: event.player,
      kind: event.kind,
      text: eventText(event, nextGame.state.cards, nextGame.mode),
    }))
    setLog(current => current.concat(entries))
    setQueue([])
    finishPlayback()
  }

  async function startGame(mode) {
    setError('')
    try {
      const data = await createGame(mode)
      setGame(data)
      setLog([])
      setQueue([])
      setShownEvent(null)
      setSelectedIndex(null)
      setInspectedUnit(null)
      setPlaying(false)
      startPlayback(data)
    } catch (err) {
      setError('Could not reach the game server. Is server.py running?')
    }
  }

  async function act(action) {
    setBusy(true)
    setError('')
    try {
      const data = await sendAction(game.game_id, action)
      setSelectedIndex(null)
      startPlayback(data)
    } catch (err) {
      setError(err.message)
    }
    setBusy(false)
  }

  // The Step button shows one event, and asks the server for the next move when the queue runs out
  async function stepOnce() {
    if (queue.length > 0) {
      showNextEvent()
      return
    }
    finishPlayback()
    setBusy(true)
    const data = await stepGame(game.game_id)
    setBusy(false)
    startPlayback(data)
  }

  // Play queued events automatically: always when playing against the AI, and when spectating with Play on
  useEffect(() => {
    if (game === null || !animating) {
      return
    }
    if (!humanMode && !playing) {
      return
    }
    const delay = humanMode ? HUMAN_EVENT_DELAY : speed
    const timer = setTimeout(showNextEvent, delay)
    return () => clearTimeout(timer)
  }, [game, queue, shownEvent, playing, speed])

  // When spectating with Play on, fetch the next move once the current one has finished showing
  useEffect(() => {
    if (game === null || humanMode || !playing || animating || game.state.winner !== null) {
      return
    }
    const timer = setTimeout(async () => startPlayback(await stepGame(game.game_id)), speed)
    return () => clearTimeout(timer)
  }, [game, queue, shownEvent, playing, speed])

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
  const finished = state.winner !== null && !animating
  const myTurn = humanMode && state.current_player === 0 && state.winner === null && !animating
  const actions = state.legal_actions

  // While events are playing, show the board as it was at that event instead of the final board
  let board = state.board
  let health = [state.players[0].base_health, state.players[1].base_health]
  if (shownEvent !== null) {
    board = shownEvent.board
    health = shownEvent.base_health
  }

  let selectedCard = null
  if (selectedIndex !== null) {
    selectedCard = state.players[0].hand[selectedIndex]
  }

  const legalTiles = []
  if (myTurn) {
    for (const action of actions) {
      if (action.kind === 'play' && action.card_id === selectedCard) {
        legalTiles.push(action)
      }
    }
  }

  function playerName(index) {
    if (humanMode) {
      return index === 0 ? 'You' : 'AI'
    }
    return `Player ${index + 1}`
  }

  function baseWasHit(index) {
    return shownEvent !== null && shownEvent.kind === 'base_hit' && shownEvent.target_player === index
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

  // While events play, the header follows the animation instead of jumping to the final turn
  let currentPlayer = state.current_player
  let turn = state.turn
  if (nextGame !== null) {
    currentPlayer = turnPlayer
    turn = nextGame.state.turn
    for (const event of queue) {
      if (event.kind === 'turn_start') {
        turn -= 1
      }
    }
  }

  let status = `${playerName(currentPlayer)} to move`
  if (humanMode) {
    status = currentPlayer === 0 ? 'Your turn' : "AI's turn"
  }
  if (finished) {
    status = 'Game over'
  }

  return (
    <div className="app">
      <header>
        <h1>SB-AI</h1>
        <span className="status">Turn {turn} · {status}</span>
        <button onClick={() => setGame(null)}>New game</button>
      </header>

      <main>
        <section className="play-area">
          {finished && (
            <div className="winner">
              {humanMode && state.winner === 0 ? 'You win!' : `${playerName(state.winner)} wins`}
            </div>
          )}

          <PlayerInfo
            name={playerName(1)}
            player={state.players[1]}
            health={health[1]}
            maxHealth={state.max_base_health}
            active={currentPlayer === 1}
            hit={baseWasHit(1)}
            side="enemy"
          />
          <Board
            board={board}
            cards={state.cards}
            event={shownEvent}
            eventNumber={eventNumber}
            legalTiles={legalTiles}
            onTileClick={clickTile}
          />
          <PlayerInfo
            name={playerName(0)}
            player={state.players[0]}
            health={health[0]}
            maxHealth={state.max_base_health}
            active={currentPlayer === 0}
            hit={baseWasHit(0)}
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
                {animating ? (
                  <button onClick={skipAnimation}>Skip</button>
                ) : (
                  <button className="primary" disabled={!myTurn || busy} onClick={() => act({ kind: 'end_turn' })}>
                    End turn
                  </button>
                )}
              </div>
            </>
          )}

          {!humanMode && (
            <SpectateControls
              playing={playing}
              speed={speed}
              finished={finished}
              busy={busy}
              onToggle={() => setPlaying(!playing)}
              onStep={stepOnce}
              onSpeedChange={setSpeed}
            />
          )}

          {error && <p className="error">{error}</p>}
        </section>

        <MoveLog log={log} seed={game.seed} />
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
