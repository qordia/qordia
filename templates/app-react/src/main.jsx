import { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';

import { TICKERS, linkInstruments } from './instrument.js';

function App() {
  const [share, setShare] = useState();
  const [shown, setShown] = useState('');
  useEffect(() => {
    linkInstruments(setShown).then((link) => setShare(() => link));
  }, []);
  return (
    <main>
      <h1>{document.title}</h1>
      {TICKERS.map((ticker) => (
        <button key={ticker} data-ticker={ticker} disabled={!share} onClick={() => share(ticker)}>
          {ticker}
        </button>
      ))}
      <p>
        Picked in another app: <output>{shown}</output>
      </p>
    </main>
  );
}

createRoot(document.getElementById('root')).render(<App />);
