function moveText(name, text) {
  if (name !== 'You') {
    return text
  }
  // "plays Recruits" becomes "play Recruits" after "You"
  const words = text.split(' ')
  words[0] = words[0].slice(0, -1)
  return words.join(' ')
}

export default function MoveLog({ log, playerName, seed }) {
  const newestFirst = [...log].reverse()

  return (
    <aside className="move-log">
      <h2>Moves</h2>
      {newestFirst.length === 0 && <p className="hint">No moves yet</p>}
      <ol>
        {newestFirst.map((entry, index) => (
          <li key={log.length - index} className={entry.player === 0 ? 'friendly' : 'enemy'}>
            <strong>{playerName(entry.player)}</strong> {moveText(playerName(entry.player), entry.text)}
          </li>
        ))}
      </ol>
      <p className="seed">Seed {seed}</p>
    </aside>
  )
}
