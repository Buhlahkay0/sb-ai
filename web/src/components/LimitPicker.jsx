// How long an AI thinks about each action, in seconds or iterations. Each unit keeps its own number when you switch.
export const DEFAULT_LIMIT = { unit: 'seconds', seconds: 1, iterations: 300000 }

const RANGES = {
  seconds: { min: 0.1, max: 120, step: 0.1 },
  iterations: { min: 1, max: 40000000, step: 1 },
}

export default function LimitPicker({ label, limit, onChange }) {
  const unit = limit.unit

  return (
    <label>
      {label}
      <input
        className={unit}
        type="number"
        {...RANGES[unit]}
        value={limit[unit]}
        onChange={event => onChange({ ...limit, [unit]: event.target.value })}
      />
      <select value={unit} onChange={event => onChange({ ...limit, unit: event.target.value })}>
        <option value="seconds">seconds</option>
        <option value="iterations">iterations</option>
      </select>
    </label>
  )
}

// What the server expects, like { seconds: 1 } or { iterations: 300000 }
export function limitSetting(limit) {
  return { [limit.unit]: Number(limit[limit.unit]) }
}
