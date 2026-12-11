export function apply(ctx, config) {
  const providers = config && Array.isArray(config.providers) ? config.providers : []
  const manualUrl = config && typeof config.manualUrl === 'string' ? config.manualUrl.trim() : ''
  const workspaces =
    config && config.workspaces && typeof config.workspaces === 'object' ? config.workspaces : undefined
  const roster =
    config && config.roster && typeof config.roster === 'object' ? config.roster : undefined
  const brand = config && config.brand && typeof config.brand === 'object' ? config.brand : undefined
  const globals = []
  if (providers.length > 0) {
    globals.push({ kind: 'global', name: '__AZOTH_PROVIDERS__', value: providers })
  }
  if (manualUrl !== '') {
    globals.push({ kind: 'global', name: '__AZOTH_MANUAL_URL__', value: manualUrl })
  }
  if (workspaces !== undefined) {
    globals.push({ kind: 'global', name: '__AZOTH_WORKSPACES__', value: workspaces })
  }
  if (roster !== undefined) {
    globals.push({ kind: 'global', name: '__AZOTH_ROSTER__', value: roster })
  }
  if (brand !== undefined) {
    globals.push({ kind: 'global', name: '__AZOTH_BRAND__', value: brand })
  }
  if (globals.length === 0) return
  ctx.on('webserver/index-inject', (table) => {
    table.push(...globals)
  })
}
