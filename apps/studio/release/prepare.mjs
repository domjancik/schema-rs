// The remote controller and the Studio site ship the same workspace SDK.
import {copyFile} from 'node:fs/promises'

await copyFile(
  new URL('../../../examples/instrument/sdk.mjs', import.meta.url),
  new URL('../web/instrument-sdk.mjs', import.meta.url)
)
