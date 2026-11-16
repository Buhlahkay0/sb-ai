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

export function createGame(mode) {
  return post('/api/games', { mode: mode })
}

export function sendAction(gameId, action) {
  return post(`/api/games/${gameId}/action`, action)
}

export function stepGame(gameId) {
  return post(`/api/games/${gameId}/step`, {})
}
