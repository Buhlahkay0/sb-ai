export default function SpectateControls({ playing, speed, finished, onToggle, onStep, onSpeedChange }) {
  return (
    <div className="turn-controls">
      <button className="primary" disabled={finished} onClick={onToggle}>
        {playing ? 'Pause' : 'Play'}
      </button>
      <button disabled={finished || playing} onClick={onStep}>
        Step
      </button>
      <label>
        Speed
        <select value={speed} onChange={event => onSpeedChange(Number(event.target.value))}>
          <option value={1200}>Slow</option>
          <option value={600}>Normal</option>
          <option value={200}>Fast</option>
        </select>
      </label>
    </div>
  )
}
