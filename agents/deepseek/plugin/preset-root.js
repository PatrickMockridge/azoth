// Selects the root agent's preset in the headless profile.
//
// The headless bundle composes no preset roster, so the registry default is never
// applied. `agent/created` fires before the session's first turn; `presets.select`
// is legal there and appends `agent-preset/selected`. A listener failure rejects
// Agent publication, so a missing preset fails the launch rather than running the
// host composition. A headless session that recorded a preset cannot be resumed.

export const name = 'azoth-preset-root'
export const inject = ['agentPresets']

export function apply(ctx, config = {}) {
  if (typeof config.preset !== 'string' || config.preset === '') {
    throw new Error('azoth-preset-root: config.preset is required')
  }
  ctx.on('agent/created', async ({ agent, source }) => {
    if (agent?.session?.header?.origin === 'subagent') return
    if (source !== 'startup') return
    const presets = ctx.get('agentPresets')
    if (presets === undefined) return
    if (presets.composedPreset(agent.ctx) !== undefined) return
    await presets.select(agent, config.preset)
  })
}
