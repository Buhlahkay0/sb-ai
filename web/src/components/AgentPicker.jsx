export default function AgentPicker({ label, value, names, onChange }) {
  let options = names
  if (options.length === 0) {
    options = [value]
  }

  return (
    <label>
      {label}
      <select value={value} onChange={event => onChange(event.target.value)}>
        {options.map(name => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
      </select>
    </label>
  )
}
