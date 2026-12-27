async function post(path, body) {
  let response
  let data
  try {
    response = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    })
    data = await response.json()
  } catch (err) {
    throw new Error('Could not reach the game server. Is server.py running?')
  }
  if (!response.ok) {
    throw new Error(data.error)
  }
  return data
}

export async function getAgents() {
  const response = await fetch('/api/agents')
  const data = await response.json()
  return data.agents
}

export async function getDecks() {
  const response = await fetch('/api/decks')
  return response.json()
}

export function createGame(settings) {
  return post('/api/games', settings)
}

export function sendAction(gameId, action) {
  return post(`/api/games/${gameId}/action`, action)
}

export function stepGame(gameId) {
  return post(`/api/games/${gameId}/step`, {})
}

// keepalive lets this finish even when the page is closing. If the server is already off, there's nothing to stop.
export function stopGame(gameId) {
  fetch(`/api/games/${gameId}/stop`, { method: 'POST', keepalive: true }).catch(() => {})
}
