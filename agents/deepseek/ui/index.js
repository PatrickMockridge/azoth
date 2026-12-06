export function apply(ctx, config) {
  const providers = config && Array.isArray(config.providers) ? config.providers : []
  const manualUrl = config && typeof config.manualUrl === 'string' ? config.manualUrl.trim() : ''
  const globals = []
  if (providers.length > 0) {
    globals.push({ kind: 'global', name: '__AZOTH_PROVIDERS__', value: providers })
  }
  if (manualUrl !== '') {
    globals.push({ kind: 'global', name: '__AZOTH_MANUAL_URL__', value: manualUrl })
  }
  if (globals.length === 0) return
  ctx.on('webserver/index-inject', (table) => {
    table.push(...globals)
  })
}
