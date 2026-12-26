import { useEffect, useState } from 'react'
import { createGame, getAgents, getDecks, sendAction, stepGame } from './api.js'
import Board from './components/Board.jsx'
import CardDetails from './components/CardDetails.jsx'
import FirstPlayerPicker from './components/FirstPlayerPicker.jsx'
import Hand from './components/Hand.jsx'
import MoveLog from './components/MoveLog.jsx'
import OptionPicker from './components/OptionPicker.jsx'
import PlayerInfo from './components/PlayerInfo.jsx'
import SpectateControls from './components/SpectateControls.jsx'
import { eventText } from './eventText.js'

const HUMAN_EVENT_DELAY = 400

export default function App() {
  const [game, setGame] = useState(null)
  const [log, setLog] = useState([])
  const [selectedIndex, setSelectedIndex] = useState(null)
  const [inspectedUnit, setInspectedUnit] = useState(null)
  const [inspectedCard, setInspectedCard] = useState(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [playing, setPlaying] = useState(false)
  const [speed, setSpeed] = useState(450)

  // Which AI plays each seat, chosen on the menu
  const [agentNames, setAgentNames] = useState([])
  const [opponent, setOpponent] = useState('rust')
  const [playerOne, setPlayerOne] = useState('rust')
  const [playerTwo, setPlayerTwo] = useState('random')
  const [thinkTime, setThinkTime] = useState(1)
  const [cores, setCores] = useState(6)

  // These two are the same for both players
  const [baseHealth, setBaseHealth] = useState(20)
  const [cardLevel, setCardLevel] = useState('5')

  const [humanFirst, setHumanFirst] = useState('random')
  const [spectateFirst, setSpectateFirst] = useState('random')

  // Which deck each side uses
  const [deckNames, setDeckNames] = useState([])
  const [humanDeck, setHumanDeck] = useState('starter')
  const [opponentDeck, setOpponentDeck] = useState('starter')
  const [playerOneDeck, setPlayerOneDeck] = useState('starter')
  const [playerTwoDeck, setPlayerTwoDeck] = useState('starter')

  useEffect(() => {
    getAgents().then(setAgentNames).catch(() => setAgentNames([]))
    getDecks().then(data => setDeckNames(data.decks)).catch(() => setDeckNames([]))
  }, [])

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
    let settings = { mode: mode, opponent: opponent, think_time: thinkTime, decks: [humanDeck, opponentDeck] }
    let firstPlayer = humanFirst
    if (mode === 'ai_vs_ai') {
      settings = { mode: mode, players: [playerOne, playerTwo], think_time: thinkTime, decks: [playerOneDeck, playerTwoDeck] }
      firstPlayer = spectateFirst
    }
    // Leaving first_player out means random
    if (firstPlayer !== 'random') {
      settings.first_player = Number(firstPlayer)
    }
    settings.workers = Number(cores)
    settings.base_health = Number(baseHealth)
    settings.card_level = Number(cardLevel)
    try {
      const data = await createGame(settings)
      setGame(data)
      setLog([])
      setQueue([])
      setShownEvent(null)
      setSelectedIndex(null)
      setInspectedUnit(null)
      setInspectedCard(null)
      setPlaying(false)
      startPlayback(data)
    } catch (err) {
      setError(err.message)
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
    const timer = setTimeout(async () => {
      setBusy(true)
      const data = await stepGame(game.game_id)
      setBusy(false)
      startPlayback(data)
    }, speed)
    return () => clearTimeout(timer)
  }, [game, queue, shownEvent, playing, speed])

  if (game === null) {
    return (
      <div className="menu">
        <h1>SB-AI</h1>
        <p>A small board game engine with an AI opponent.</p>
        <div className="menu-option">
          <h2>Play vs AI</h2>
          <OptionPicker label="Opponent" value={opponent} names={agentNames} onChange={setOpponent} />
          <OptionPicker label="Your deck" value={humanDeck} names={deckNames} onChange={setHumanDeck} />
          <OptionPicker label="AI deck" value={opponentDeck} names={deckNames} onChange={setOpponentDeck} />
          <FirstPlayerPicker value={humanFirst} seatNames={['You', 'AI']} onChange={setHumanFirst} />
          <button className="primary" onClick={() => startGame('human_vs_ai')}>Play</button>
        </div>
        <div className="menu-option">
          <h2>Watch AI vs AI</h2>
          <OptionPicker label="Player 1" value={playerOne} names={agentNames} onChange={setPlayerOne} />
          <OptionPicker label="Player 1 deck" value={playerOneDeck} names={deckNames} onChange={setPlayerOneDeck} />
          <OptionPicker label="Player 2" value={playerTwo} names={agentNames} onChange={setPlayerTwo} />
          <OptionPicker label="Player 2 deck" value={playerTwoDeck} names={deckNames} onChange={setPlayerTwoDeck} />
          <FirstPlayerPicker value={spectateFirst} seatNames={['Player 1', 'Player 2']} onChange={setSpectateFirst} />
          <button onClick={() => startGame('ai_vs_ai')}>Watch</button>
        </div>
        <div className="menu-option">
          <h2>Settings</h2>
          <label>
            Base health
            <input
              type="number"
              min="1"
              max="100"
              step="1"
              value={baseHealth}
              onChange={event => setBaseHealth(event.target.value)}
            />
          </label>
          <OptionPicker label="Card level" value={cardLevel} names={['1', '2', '3', '4', '5']} onChange={setCardLevel} />
          <span className="hint">
            Both are the same for each player. A card with its own level in the deck file, like "doppelbocks:3", keeps
            that level.
          </span>
          <label>
            AI thinking time
            <input
              type="number"
              min="0.1"
              max="120"
              step="0.1"
              value={thinkTime}
              onChange={event => setThinkTime(Number(event.target.value))}
            />
            seconds
          </label>
          <label>
            Cores
            <input
              type="number"
              min="1"
              max="16"
              step="1"
              value={cores}
              onChange={event => setCores(event.target.value)}
            />
          </label>
          <span className="hint">
            The time is for each action, not the whole turn. These don't change the random AI.
          </span>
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
  let frontlines = state.frontlines
  if (shownEvent !== null) {
    board = shownEvent.board
    health = shownEvent.base_health
    frontlines = shownEvent.frontlines
  }

  let selectedCard = null
  if (selectedIndex !== null) {
    selectedCard = state.players[0].hand[selectedIndex]
  }

  // Most cards are played on a tile. A spell without a target (like Bladestorm) gets a Cast button instead.
  const legalTiles = []
  let castAction = null
  if (myTurn) {
    for (const action of actions) {
      if (action.kind === 'play' && action.card_id === selectedCard) {
        if (action.row === null) {
          castAction = action
        } else {
          legalTiles.push(action)
        }
      }
    }
  }

  let hint = 'Pick a card, or click a unit to inspect it'
  if (castAction !== null) {
    hint = 'Press Cast to use this spell'
  } else if (selectedCard) {
    hint = 'Pick a highlighted tile'
  }

  function seatLabel(index) {
    const agent = game.agents[index]
    if (agent === null) {
      return playerName(index)
    }
    return `${playerName(index)} (${agent})`
  }

  function playerName(index) {
    if (humanMode) {
      return index === 0 ? 'You' : 'AI'
    }
    return `Player ${index + 1}`
  }

  function baseWasHit(index) {
    if (shownEvent === null || shownEvent.target_player !== index) {
      return false
    }
    return shownEvent.kind === 'base_hit' || shownEvent.kind === 'base_damage'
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
  if (busy) {
    status = 'AI is thinking…'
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
            name={seatLabel(1)}
            player={state.players[1]}
            health={health[1]}
            maxHealth={state.max_base_health}
            active={currentPlayer === 1}
            hit={baseWasHit(1)}
            side="enemy"
          />
          <Board
            board={board}
            frontlines={frontlines}
            cards={state.cards}
            event={shownEvent}
            eventNumber={eventNumber}
            legalTiles={legalTiles}
            onTileClick={clickTile}
          />
          <PlayerInfo
            name={seatLabel(0)}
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
                onInspect={setInspectedCard}
                onCycle={cardId => act({ kind: 'cycle', card_id: cardId })}
              />
              <div className="turn-controls">
                <span className="hint">{hint}</span>
                {castAction !== null && !animating && (
                  <button className="primary" disabled={busy} onClick={() => act(castAction)}>
                    Cast
                  </button>
                )}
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

      {inspectedCard !== null && (
        <CardDetails card={state.cards[inspectedCard]} onClose={() => setInspectedCard(null)} />
      )}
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
