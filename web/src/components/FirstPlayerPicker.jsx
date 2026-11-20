// value is 'random', '0' or '1'. seatNames gives the label for each seat.
export default function FirstPlayerPicker({ value, seatNames, onChange }) {
  return (
    <label>
      Goes first
      <select value={value} onChange={event => onChange(event.target.value)}>
        <option value="random">Random</option>
        <option value="0">{seatNames[0]}</option>
        <option value="1">{seatNames[1]}</option>
      </select>
    </label>
  )
}
