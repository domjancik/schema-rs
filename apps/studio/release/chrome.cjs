// Only the isolated Linux CI profiles need a software WebGPU adapter.
module.exports = process.env.GITHUB_ACTIONS === 'true' && process.platform === 'linux'
  ? {channel:'chrome', args:['--enable-unsafe-webgpu', '--use-vulkan=swiftshader',
      '--enable-features=Vulkan', '--use-angle=vulkan']}
  : {channel:'chrome'}
