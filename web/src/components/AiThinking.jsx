export default function AiThinking({ log }) {
  const searches = log.filter(entry => entry.search !== undefined)
  const newestFirst = [...searches].reverse()

  return (
    <section className="side-box ai-thinking">
      <h2>AI thinking</h2>
      {newestFirst.length === 0 && <p className="hint">Nothing yet</p>}
      <ol>
        {newestFirst.map((entry, index) => (
          <li key={searches.length - index} className={entry.player === 0 ? 'friendly' : 'enemy'}>
            {entry.text}
            <span className="search">{searchText(entry.search)}</span>
          </li>
        ))}
      </ol>
    </section>
  )
}

function searchText(search) {
  // The AI skips the search when it has one legal move or can win right away
  if (search.iterations === 0) {
    return 'No search needed'
  }
  return `${search.iterations.toLocaleString()} iterations, ${search.seconds.toFixed(2)} s`
}
