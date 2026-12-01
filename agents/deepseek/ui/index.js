export function apply(ctx, config) {
  const providers = config && Array.isArray(config.providers) ? config.providers : []
  if (providers.length === 0) return
  ctx.on('webserver/index-inject', (table) => {
    table.push({ kind: 'global', name: '__AZOTH_PROVIDERS__', value: providers })
  })
}
