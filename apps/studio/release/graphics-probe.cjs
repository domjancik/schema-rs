// Isolated browser tests only. Never log page URLs, request data or credentials.
module.exports=async page=>{
  page.on('console',message=>{
    if(message.type()==='info' && message.text().startsWith('Studio diagnostics '))console.log(message.text())
  })
  await page.addInitScript(()=>{
    const report=data=>console.info('Studio diagnostics '+JSON.stringify(data))
    if(globalThis.GPUAdapter){
      const request=GPUAdapter.prototype.requestDevice
      GPUAdapter.prototype.requestDevice=async function(...args){
        const device=await request.apply(this,args)
        report({adapter:this.info?.architecture||'unreported'})
        device.lost.then(info=>report({lost:info.reason}))
        device.addEventListener('uncapturederror',event=>report({gpuError:event.error.constructor.name}))
        return device
      }
    }
    setTimeout(()=>{
      const canvas=document.querySelector('#studio')
      report({gpu:Boolean(navigator.gpu),loading:document.querySelector('#loading')?.textContent?.slice(0,120),
        recovery:document.querySelector('#recovery')?.open,inspecting:Boolean(canvas?.dataset.state),
        controls:document.querySelectorAll('#controls button').length})
    },12000)
  })
}
