import '@testing-library/jest-dom/vitest'
import {afterEach,vi} from 'vitest'
import {cleanup} from '@testing-library/react'

/** Node 26 provides an experimental global storage accessor which can shadow
 * jsdom's Window storage. Use a test-only implementation, never runtime code. */
const storage:Record<string,unknown>=Object.create(null)
Object.defineProperties(storage,{
  setItem:{value:(key:string,value:string)=>{storage[key]=String(value)}},
  getItem:{value:(key:string)=>typeof storage[key]==='string'?storage[key]:null},
  removeItem:{value:(key:string)=>{delete storage[key]}},
  clear:{value:()=>{for(const key of Object.keys(storage))delete storage[key]}},
  key:{value:(index:number)=>Object.keys(storage)[index]??null},
  length:{get:()=>Object.keys(storage).length}
})
vi.stubGlobal('localStorage',storage)
afterEach(()=>{cleanup();localStorage.clear()})
