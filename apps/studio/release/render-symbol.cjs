// Run from apps/studio with the same playwright-core + Chrome as the PWA tests.
// The canonical mark is drawn by Vello and embedded verbatim in the loader.
// Only platform icon slots need bitmaps. No browser or font at build time.
const fs=require('node:fs/promises')
const {chromium}=require('playwright-core')
async function generate(){
  const svg=await fs.readFile('assets/schema-symbol.svg','utf8')
  const browser=await chromium.launch(require('./chrome.cjs'))
  try {
    const page=await browser.newPage({offline:true})
    for(const [name,size,ratio] of [
      ['schema-logo-dark-512',512,.79],['icon-192',192,.79],
      ['icon-maskable-512',512,.62],['apple-touch-icon',180,.75]
    ]){
      const png=await page.evaluate(async({svg,size,ratio})=>{
        const canvas=document.createElement('canvas')
        canvas.width=canvas.height=size
        const ctx=canvas.getContext('2d')
        ctx.fillStyle='#0b1019'
        ctx.fillRect(0,0,size,size)
        const side=Math.round(size*ratio),offset=(size-side)/2
        const image=new Image()
        image.src='data:image/svg+xml,'+encodeURIComponent(svg.replace('<svg ','<svg width="'+side+'" height="'+side+'" '))
        await image.decode()
        ctx.drawImage(image,offset,offset)
        return canvas.toDataURL().split(',')[1]
      },{svg,size,ratio})
      await fs.writeFile('web/'+name+'.png',Buffer.from(png,'base64'))
    }
    await fs.copyFile('web/schema-logo-dark-512.png','assets/schema-logo-dark-512.png')
  }finally{await browser.close()}
}
generate().catch(error=>{console.error(error);process.exitCode=1})
