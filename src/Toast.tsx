import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';

/** The first text comes in the address as hex, because the window is not listening yet */
const decode = (hex: string) => new TextDecoder().decode(Uint8Array.from(hex.match(/../g) ?? [], b => parseInt(b, 16)));

export function Toast({ hex }: { hex: string }) {
  const [text, setText] = useState(() => decode(hex));
  useEffect(() => {
    const stop = listen<string>('toast', e => setText(e.payload));
    return () => {
      void stop.then(f => f());
    };
  }, []);
  return (
    <div className="toast" role="status">
      {text}
    </div>
  );
}
