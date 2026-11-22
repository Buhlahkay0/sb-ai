async function post(path, body) {
  const response = await fetch(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  })
  const data = await response.json()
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
