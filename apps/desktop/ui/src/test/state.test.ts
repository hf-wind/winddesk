import {describe,it,expect} from 'vitest'
import {newerState,validateEndpoint,formatTime,playbackFraction,type DeskState,type MediaPreview} from '../state'
const state:DeskState={connected:false,apiUrl:null,deviceName:null,mediaEnabled:false,sharing:false,autostart:false,status:'disconnected',error:null,preview:null,revision:3}
const media:MediaPreview={title:'Example',artist:null,album:null,kind:'music',playing:true,positionMs:null,durationMs:null}
describe('renderer state contracts',()=>{
 it('never overwrites a higher state revision',()=>{
  expect(newerState(state,{...state,revision:2,sharing:true})).toBe(state)
  expect(newerState(state,{...state,revision:4,sharing:true}).sharing).toBe(true)
 })
 it('accepts only https endpoints or local HTTP including API paths',()=>{
  expect(validateEndpoint('https://blog.example/api/v3/')).toBe('https://blog.example/api/v3')
  expect(validateEndpoint('http://127.0.0.1:2334')).toBe('http://127.0.0.1:2334')
  expect(validateEndpoint('http://example.com')).toBeNull()
  expect(validateEndpoint('https://user:password@example.com')).toBeNull()
  expect(validateEndpoint('https://example.com/?token=bad')).toBeNull()
  expect(validateEndpoint('https://example.com/#key')).toBeNull()
 })
 it('preserves unavailable values and legitimate zero',()=>{
  expect(formatTime(null)).toBeNull()
  expect(formatTime(0)).toEqual('0:00')
  expect(formatTime(3_661_000)).toEqual('1:01:01')
  expect(playbackFraction(media)).toBeNull()
  expect(playbackFraction({...media,positionMs:0,durationMs:1000})).toBe(0)
  expect(playbackFraction({...media,positionMs:2000,durationMs:1000})).toBe(1)
  expect(playbackFraction({...media,positionMs:0,durationMs:0})).toBeNull()
 })
})
