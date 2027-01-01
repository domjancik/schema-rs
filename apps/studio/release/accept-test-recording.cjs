// Only for isolated pages with the Stagehand endpoint intercepted by the test.
module.exports=async function acceptTestRecording(page){
 if(!await page.locator('script[data-recording="30"]').count())return
 const session=page.evaluate(()=>window.stagehandRecordingSession())
 await page.getByRole('button',{name:'Continue and send'}).click()
 await session
}
