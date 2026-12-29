import type {SVGProps} from 'react'
export type IconName = 'logo' | 'home' | 'plug' | 'shield' | 'settings' | 'music' | 'refresh' | 'arrow' | 'check' | 'info' | 'eye' | 'eyeoff' | 'lock' | 'signal' | 'cloud' | 'pause' | 'play' | 'globe' | 'moon' | 'sun' | 'close' | 'computer'
const paths: Record<IconName, React.ReactNode> = {
  logo: <><path d="M3.8 8.3h9.9c2.1 0 3.2-1.4 3.2-3.1 0-1.7-1.4-3-3.1-3"/><path d="M2.9 12.7h15.5a3.2 3.2 0 1 1 0 6.4M6.7 17h5.1a2.4 2.4 0 1 1 0 4.8"/></>,
  home: <><path d="m3 10 9-7 9 7v10a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z"/></>,
  plug:<><path d="M9 3v5m6-5v5M7 8h10v3a5 5 0 0 1-5 5v5M5 8h14"/></>,
  shield:<path d="M12 3 4 6v6a10 10 0 0 0 8 9 10 10 0 0 0 8-9V6z"/>,
  settings:<><path d="m10 3 4 0 .6 2.5 2.2 1.2 2.4-.7 2 3.5-1.8 1.8v2.4l1.8 1.8-2 3.5-2.4-.7-2.2 1.2L14 21h-4l-.6-2.5-2.2-1.2-2.4.7-2-3.5 1.8-1.8v-2.4L2.8 9.5l2-3.5 2.4.7 2.2-1.2z"/><circle cx="12" cy="12" r="3"/></>,
  music:<><path d="M9 18V5l11-2v13M9 9l11-2"/><ellipse cx="6" cy="18" rx="3" ry="2.5"/><ellipse cx="17" cy="16" rx="3" ry="2.5"/></>,
  refresh:<><path d="M20 6v5h-5M4 18v-5h5"/><path d="M20 11a8 8 0 0 0-14-5M4 13a8 8 0 0 0 14 5"/></>,
  arrow:<path d="m9 6 6 6-6 6"/>,check:<path d="m5 12 4 4L19 6"/>,
  info:<><circle cx="12" cy="12" r="9"/><path d="M12 11v5m0-8h.01"/></>,
  eye:<><path d="M2 12s4-6 10-6 10 6 10 6-4 6-10 6S2 12 2 12Z"/><circle cx="12" cy="12" r="2.5"/></>,
  eyeoff:<><path d="M3 3l18 18M10 6a13 13 0 0 1 2 0c6 0 10 6 10 6a18 18 0 0 1-4 4M6.5 6.5C3.5 8.4 2 12 2 12s4 6 10 6a13 13 0 0 0 4-.7"/></>,
  lock:<><rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/></>,
  signal:<><path d="M5 18v-3m5 3v-7m5 7V7m5 11V3"/></>,
  cloud:<path d="M6 18a4.3 4.3 0 0 1-.1-8.6A6.2 6.2 0 0 1 18 8a5 5 0 0 1 0 10z"/>,
  pause:<><path d="M9 5v14m6-14v14" strokeWidth="3"/></>,
  play:<path d="m8 5 12 7-12 7z"/>,
  globe:<><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 4 6 4 9s-1 6-4 9c-3-3-4-6-4-9s1-6 4-9Z"/></>,
  moon:<path d="M20.5 15.5A9 9 0 0 1 8.5 3.5a9 9 0 1 0 12 12Z"/>,
  sun:<><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/></>,
  close:<path d="m6 6 12 12M18 6 6 18"/>,
  computer:<><rect x="3" y="4" width="18" height="13" rx="2"/><path d="M9 21h6m-3-4v4"/></>,
}
export function Icon({name, ...props}: {name: IconName} & SVGProps<SVGSVGElement>) {
  return <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" {...props}>{paths[name]}</svg>
}
