export default function SpectateControls({ playing, speed, finished, busy, onToggle, onStep, onSpeedChange }) {
  return (
    <div className="turn-controls">
      <button className="primary" disabled={finished} onClick={onToggle}>
        {playing ? 'Pause' : 'Play'}
      </button>
      <button disabled={finished || playing || busy} onClick={onStep}>
        Step
      </button>
      <label>
        Speed
        <select value={speed} onChange={event => onSpeedChange(Number(event.target.value))}>
          <option value={900}>Slow</option>
          <option value={450}>Normal</option>
          <option value={150}>Fast</option>
        </select>
      </label>
    </div>
  )
}
