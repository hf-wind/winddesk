import {act,render,screen,waitFor} from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import {describe,it,expect,vi} from 'vitest'
import {App} from '../App'
import type {Bridge,Commands,DeskState} from '../state'

const initial:DeskState={connected:false,apiUrl:null,deviceName:null,mediaEnabled:false,sharing:false,autostart:false,status:'disconnected',error:null,preview:null,revision:1}
const sample={title:'Synthetic track — fixture only',artist:'Fixture artist',album:null,kind:'music',playing:true,positionMs:null,durationMs:null}
function fixture(overrides:Partial<DeskState>={}) {
 let state={...initial,...overrides}
 let emit:(next:DeskState)=>void=()=>{}
 const command=vi.fn(async (name:keyof Commands,args:unknown)=>{
  if(name==='get_state')return state
  if(name==='pair_device'){
   const data=args as Commands['pair_device']
   state={...state,connected:true,apiUrl:data.apiUrl,deviceName:data.deviceName,sharing:false,status:'paired',revision:state.revision+1}
  } else if(name==='set_media_enabled') {
   state={...state,mediaEnabled:(args as Commands['set_media_enabled']).enabled,revision:state.revision+1}
  } else if(name==='set_sharing'){
   state={...state,sharing:(args as Commands['set_sharing']).enabled,revision:state.revision+1}
  } else if(name==='set_autostart'){
   state={...state,autostart:(args as Commands['set_autostart']).enabled,revision:state.revision+1}
  } else if(name==='disconnect_device'){
   state={...state,connected:false,storageFault:false,sharing:false,apiUrl:null,deviceName:null,revision:state.revision+1}
  }
  emit(state)
  return state
 })
 const bridge:Bridge={command: command as Bridge['command'],subscribe:async listener=>{emit=listener;return()=>{emit=()=>{}}}}
 return {bridge,command,send:(next:DeskState)=>emit(next)}
}
async function mount(f=fixture()){
 localStorage.setItem('winddesk.ui.language','en')
 const user=userEvent.setup()
 render(<App bridge={f.bridge}/>)
 await screen.findByRole('heading',{name:'Overview'})
 await screen.findByRole('switch',{name:'Read local media'})
 return {...f,user}
}

describe('WindDesk desktop UI',()=>{
 it('defaults to local preview off, pairing absent and sharing unavailable',async()=>{
  await mount()
  expect(screen.getByRole('switch',{name:'Read local media'})).toHaveAttribute('aria-checked','false')
  expect(screen.getByRole('switch',{name:'Public sharing'})).toBeDisabled()
  expect(screen.getByText('Visible only on this device')).toBeVisible()
 })
 it('requires explicit media opt-in and refreshes from the real bridge',async()=>{
  const {user,command}=await mount()
  await user.click(screen.getByRole('button',{name:'Enable local preview'}))
  expect(command).toHaveBeenCalledWith('set_media_enabled',{enabled:true})
  await screen.findByText('No media information yet')
  await user.click(screen.getByRole('button',{name:'Refresh preview'}))
  expect(command).toHaveBeenCalledWith('refresh_preview',undefined)
 })
 it('shows honest unknown timeline fields, no fabricated progress bar',async()=>{
  await mount(fixture({mediaEnabled:true,preview:sample}))
  expect(screen.getByText(sample.title)).toBeVisible()
  expect(screen.getByText('Complete progress not available')).toBeVisible()
  expect(screen.queryByRole('progressbar')).not.toBeInTheDocument()
 })
 it('pairs with the typed endpoint and code but does not enable sharing',async()=>{
  const {user,command}=await mount()
  await user.click(screen.getByRole('button',{name:'Integrations'}))
  await user.type(screen.getByLabelText('API URL'),'https://blog.example/api/v3/')
  await user.type(screen.getByLabelText('Device name'),'Test PC')
  await user.type(screen.getByLabelText('One-time pairing code'),'test-one-time-code')
  await user.click(screen.getByRole('button',{name:'Pair device'}))
  await screen.findByText('Connection is configured; sharing can be controlled separately.')
  expect(command).toHaveBeenCalledWith('pair_device',{apiUrl:'https://blog.example/api/v3',deviceName:'Test PC',code:'test-one-time-code'})
  expect(command).not.toHaveBeenCalledWith('set_sharing',{enabled:true})
  expect(localStorage.getItem('test-one-time-code')).toBeNull()
 })
 it('blocks remote insecure endpoints before invoking pairing',async()=>{
  const {user,command}=await mount()
  await user.click(screen.getByRole('button',{name:'Integrations'}))
  await user.type(screen.getByLabelText('API URL'),'http://remote.example')
  await user.type(screen.getByLabelText('Device name'),'Test PC')
  await user.type(screen.getByLabelText('One-time pairing code'),'code')
  await user.click(screen.getByRole('button',{name:'Pair device'}))
  expect(screen.getByRole('alert')).toHaveTextContent('Use an HTTPS API URL')
  expect(command.mock.calls.some(call=>call[0]==='pair_device')).toBe(false)
 })
 it('allows sharing only after explicit activation and permits pausing',async()=>{
  const {user,command}=await mount(fixture({connected:true,mediaEnabled:true,status:'paired'}))
  const control=screen.getByRole('switch',{name:'Public sharing'})
  await user.click(control)
  await waitFor(()=>expect(control).toHaveAttribute('aria-checked','true'))
  await user.click(control)
  expect(command).toHaveBeenCalledWith('set_sharing',{enabled:false})
 })
 it('requires confirmation to disconnect and allows cancelling',async()=>{
  const {user,command}=await mount(fixture({connected:true,mediaEnabled:true,sharing:true,status:'active'}))
  await user.click(screen.getByRole('button',{name:'Integrations'}))
  await user.click(screen.getByRole('button',{name:'Disconnect'}))
  await user.click(screen.getByRole('button',{name:'Cancel'}))
  expect(command.mock.calls.some(call=>call[0]==='disconnect_device')).toBe(false)
  await user.click(screen.getByRole('button',{name:'Disconnect'}))
  const group=screen.getByRole('group',{name:'Confirm disconnection'})
  const buttons=group.querySelectorAll('button')
  await user.click(buttons[1]!)
  await waitFor(()=>expect(command).toHaveBeenCalledWith('disconnect_device',undefined))
 })
 it('requires explicit recovery when stored credentials cannot be read',async()=>{
  const {user,command}=await mount(fixture({storageFault:true,error:'Credential record unavailable'}))
  await user.click(screen.getByRole('button',{name:'Integrations'}))
  expect(screen.queryByRole('button',{name:'Pair device'})).not.toBeInTheDocument()
  await user.click(screen.getByRole('button',{name:'Clear unavailable credentials'}))
  await user.click(screen.getByRole('button',{name:'Clear credentials'}))
  await waitFor(()=>expect(command).toHaveBeenCalledWith('disconnect_device',undefined))
  expect(await screen.findByRole('button',{name:'Pair device'})).toBeInTheDocument()
 })
 it('renders newer event state and ignores stale state',async()=>{
  const {send}=await mount()
  act(()=>send({...initial,revision:5,mediaEnabled:true,preview:sample}))
  expect(screen.getByText(sample.title)).toBeVisible()
  act(()=>send({...initial,revision:4}))
  expect(screen.getByText(sample.title)).toBeVisible()
 })
 it('sends autostart command then stores only theme and language preferences',async()=>{
  const {user,command}=await mount()
  await user.click(screen.getByRole('button',{name:'Settings'}))
  await user.click(screen.getByRole('switch',{name:'Launch at sign-in'}))
  expect(command).toHaveBeenCalledWith('set_autostart',{enabled:true})
  await user.selectOptions(screen.getByLabelText('Appearance'),'dark')
  expect(document.documentElement.dataset.theme).toBe('dark')
  expect(localStorage.getItem('winddesk.ui.theme')).toBe('dark')
  expect(Object.keys(localStorage).sort()).toEqual(['winddesk.ui.language','winddesk.ui.theme'])
 })
})
