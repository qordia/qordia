<script>
  import { TICKERS, linkInstruments } from './instrument.js';

  const title = document.title;
  let share = $state();
  let shown = $state('');
  linkInstruments((ticker) => (shown = ticker)).then((link) => (share = link));
</script>

<main>
  <h1>{title}</h1>
  {#each TICKERS as ticker (ticker)}
    <button data-ticker={ticker} disabled={!share} onclick={() => share(ticker)}>{ticker}</button>
  {/each}
  <p>Picked in another app: <output>{shown}</output></p>
</main>
