// Isolated test profiles only. Forcing ANGLE Vulkan can leave navigator.gpu
// present while requestAdapter() returns null on a machine without a GPU.
const software = (process.env.GITHUB_ACTIONS === 'true' && process.platform === 'linux')
  || process.env.STUDIO_TEST_SWIFTSHADER === '1'
module.exports = software
  ? {channel:'chrome', args:['--enable-unsafe-webgpu', '--use-angle=swiftshader']}
  : {channel:'chrome'}
