export default function MoveLog({ log, seed }) {
  const newestFirst = [...log].reverse()

  return (
    <section className="side-box move-log">
      <h2>Moves</h2>
      {newestFirst.length === 0 && <p className="hint">No moves yet</p>}
      <ol>
        {newestFirst.map((entry, index) => {
          let className = entry.player === 0 ? 'friendly' : 'enemy'
          if (entry.kind === 'turn_start') {
            className = 'turn-line'
          }
          return (
            <li key={log.length - index} className={className}>
              {entry.text}
            </li>
          )
        })}
      </ol>
      <p className="seed">Seed {seed}</p>
    </section>
  )
}
