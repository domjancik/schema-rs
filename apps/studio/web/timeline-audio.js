// Each occurrence of a nested clip gets a separate streaming media element.
// Never interpret a resource key from a project as a URL.
(() => {
  let context, pending, generation = 0, lastEpoch
  const assets = new Map(), tracks = new Map(), external = new Map()
  const stop = key => {
    const track = tracks.get(key)
    track.audio.pause()
    track.node.disconnect()
    track.gain.disconnect()
    track.audio.removeAttribute('src')
    track.audio.load()
    tracks.delete(key)
  }
  const reset = () => { for (const key of tracks.keys()) stop(key) }
  globalThis.enableTimelineAudio = () => {
    if (!globalThis.AudioContext) return
    context ??= new AudioContext()
    if (context.state === 'suspended') context.resume().catch(() => {})
  }
  globalThis.chooseTimelineAudio = id => {
    const token = ++generation
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = 'audio/*'
    input.onchange = async () => {
      const file = input.files[0]
      if (!file) return
      const url = URL.createObjectURL(file)
      const media = new Audio()
      media.preload = 'metadata'
      try {
        await new Promise((resolve, reject) => {
          media.onloadedmetadata = resolve
          media.onerror = reject
          media.src = url
        })
        if (!(Number.isFinite(media.duration) && media.duration > 0)) throw Error()
        const bytes = file.size <= 8 * 1024 * 1024 ? new Uint8Array(await file.arrayBuffer()) : new Uint8Array()
        if (token !== generation) return
        pending = {meta: {name: file.name, duration: media.duration}, bytes}
        if (!bytes.length) {
          if (external.has(id)) URL.revokeObjectURL(external.get(id))
          external.set(id, url)
        }
      } catch {
        if (token === generation) pending = {meta: {error: 'Unsupported or unreadable audio'}}
      } finally {
        if (external.get(id) !== url) URL.revokeObjectURL(url)
      }
    }
    input.click()
  }
  globalThis.audioReady = () => {
    if (!pending?.meta) return ''
    const s = JSON.stringify(pending.meta)
    delete pending.meta
    return s
  }
  globalThis.audioBytes = () => {
    const bytes = pending.bytes
    pending = undefined
    return bytes
  }
  globalThis.clearTimelineAssets = () => {
    reset()
    for (const url of assets.values()) URL.revokeObjectURL(url)
    assets.clear()
  }
  globalThis.audioAsset = (id, bytes) => {
    assets.set(id, URL.createObjectURL(new Blob([bytes.slice()])))
  }
  globalThis.syncTimelineAudio = json => {
    const frame = JSON.parse(json)
    if (!frame.playing || frame.epoch !== lastEpoch) reset()
    lastEpoch = frame.epoch
    if (!frame.playing) return ''
    if (!context || context.state !== 'running') {
      reset()
      return 'Press Play to enable local audio'
    }
    const active = new Set(frame.voices.map(v => JSON.stringify(v.path)))
    for (const k of tracks.keys()) if (!active.has(k)) stop(k)
    const status = new Set()
    for (const v of frame.voices) {
      const k = JSON.stringify(v.path)
      const url = assets.get(v.asset) || external.get(v.asset)
      if (tracks.has(k) && tracks.get(k).url !== url) stop(k)
      if (!url) { status.add('Missing audio · relink on this device'); continue }
      if (external.get(v.asset) === url) status.add('Local file · relink after reopening')
      let track = tracks.get(k)
      if (!track) {
        const audio = new Audio(url)
        audio.preservesPitch = false
        const node = context.createMediaElementSource(audio)
        const gain = context.createGain()
        node.connect(gain).connect(context.destination)
        track = {url, audio, node, gain}
        tracks.set(k, track)
        audio.onerror = () => { track.error = 'Audio decode failed' }
      }
      try {
        const {audio, gain} = track
        gain.gain.value = v.gain
        audio.playbackRate = v.rate
        if (!track.started || Math.abs(audio.currentTime - v.offset) > 0.12 * v.rate) audio.currentTime = v.offset
        if (!track.started) {
          track.started = true
          audio.play().catch(() => { track.error = 'Audio blocked or unsupported' })
        }
      } catch { track.error = 'Unsupported seek or playback rate' }
      if (track.error) { track.audio.pause(); status.add(track.error) }
    }
    return [...status].join(' · ')
  }
  addEventListener('pagehide', () => {
    reset()
    for (const url of external.values()) URL.revokeObjectURL(url)
    external.clear()
  })
})()
