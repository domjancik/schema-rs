// Isolated test profiles only. Forcing ANGLE Vulkan can leave navigator.gpu
// present while requestAdapter() returns null on a machine without a GPU.
const software = (process.env.GITHUB_ACTIONS === 'true' && process.platform === 'linux')
  || process.env.STUDIO_TEST_SWIFTSHADER === '1'
// The integration job supplies the Mesa CPU Vulkan driver for full Stage
// rendering. Keep browser flags out of the application and normal local tests.
const mesa = process.platform === 'linux' && process.env.STUDIO_TEST_MESA === '1'
module.exports = mesa
  ? {channel:'chrome', args:['--enable-unsafe-webgpu','--enable-features=Vulkan',
      '--use-vulkan=native','--use-angle=vulkan']}
  : software
  ? {channel:'chrome', args:['--enable-unsafe-webgpu', '--use-angle=swiftshader']}
  : {channel:'chrome'}
