<script lang="ts">
  // A vertical meter: the party's band edges as marks, the encounter's XP (multiplied, by the 2014 rules) as the fill,
  // the band named above it. Rated by both rulesets, it has a bar for each on one scale, the first with
  // its band names and XP on the left, the last on the right.
  // Missing data gives no rating ("–") and says what's missing where the XP total goes.
  import { strings } from "$lib/strings";
  import { BANDS, type Difficulty, type Rules } from "./difficulty";

  let {
    results,
    partySize,
    monsterCount,
    budgetError = null,
  }: {
    /** One per ruleset shown, at least one. */
    results: { rules: Rules; result: Difficulty }[];
    partySize: number;
    monsterCount: number;
    budgetError?: string | null;
  } = $props();

  const t = strings.encounters.meter;
  const fmt = new Intl.NumberFormat();
  const both = $derived(results.length > 1);
  const highest = $derived(Math.max(...results.map((r) => r.result.edges[3])));
  // Headroom above the last edge, so a total just over it still shows below the top.
  const top = $derived(Math.max(highest * 1.2, 1));
  const pct = (xp: number) => `${Math.min(100, (xp / top) * 100)}%`;
  const showEdges = $derived(partySize > 0 && highest > 0);
  // Each band's name sits in the middle of its stretch of the meter.
  const middle = (edges: number[], i: number) => ((edges[i - 1] ?? 0) + (edges[i] ?? top)) / 2;

  function xpText({ adjusted, multiplier }: Difficulty) {
    const xp = t.xp(fmt.format(Math.round(adjusted)));
    return multiplier === null || multiplier === 1 ? xp : `${xp} ${t.multiplied(fmt.format(multiplier))}`;
  }

  /** Without a rating, the reason takes the XP total's place: the most important one only, so the meter never moves. */
  function noteFor(result: Difficulty): { text: string; warn: boolean } | null {
    if (budgetError) return { text: t.budgetFailed, warn: true };
    if (result.noTable) return { text: t.noBudgets, warn: true };
    if (result.multiplier === null) return { text: t.noMultipliers, warn: true };
    if (partySize === 0) return { text: t.noParty, warn: false };
    if (result.missingLevels) return { text: t.missingLevels(result.missingLevels), warn: true };
    if (result.unknownXp) return { text: t.unknownXp(result.unknownXp), warn: true };
    if (monsterCount === 0) return { text: t.noMonsters, warn: false };
    return null;
  }

  // The meter is one image to screen readers, so its label says what the names and numbers on it show.
  function describe(rules: Rules, edges: number[]) {
    const xp = (i: number) => fmt.format(Math.floor(edges[i]));
    return BANDS.map((band, i) => {
      const name = t.bands[rules][band];
      if (rules === "2014") return i === 0 ? t.below(name, xp(0)) : t.from(name, xp(i - 1)); // a threshold starts its band
      return i < edges.length ? t.upTo(name, xp(i)) : t.above(name);
    }).join(", ");
  }
  const scaleLabel = $derived(results.map(({ rules, result }) => (both ? `${rules}: ` : "") + describe(rules, result.edges)).join(". "));
</script>

<section class="meter" aria-label={t.title}>
  <!-- Always two lines per ruleset (under its year, when both show): the band (or "–") and the XP total (or why there's no rating). -->
  <div class="readings" class:both role="status">
    {#each results as { rules, result } (rules)}
      {@const note = noteFor(result)}
      <div class="reading">
        {#if both}<span class="year">{rules}</span>{/if}
        <span class="band band-{result.band ?? 'none'}">{result.band ? t.bands[rules][result.band] : t.noRating}</span>
        <span class="xp" class:warn={note?.warn} title={note?.text}>{note ? note.text : xpText(result)}</span>
      </div>
    {/each}
    {#if budgetError}<span class="sr-only">{budgetError}</span>{/if}
  </div>

  <div class="scale" class:both role="img" aria-label={showEdges ? scaleLabel : t.label}>
    {#each results as { rules, result }, at (rules)}
      <div class="bar">
        <div class="track">
          {#if showEdges && result.edges[3] > 0}
            {@const left = at < results.length - 1}
            <div class="fill band-{result.band ?? 'none'}" style:height={pct(result.adjusted)}></div>
            {#each result.edges as xp, i (i)}
              <div class="mark" style:bottom={pct(xp)}>
                <span class="threshold" class:left>{t.xp(fmt.format(Math.floor(xp)))}</span>
              </div>
            {/each}
            {#each BANDS as band, i (band)}
              <span class="band-label" class:left class:current={band === result.band} style:bottom={pct(middle(result.edges, i))}>{t.bands[rules][band]}</span>
            {/each}
            {#if result.total > 0}<div class="marker" style:bottom={pct(result.adjusted)}></div>{/if}
          {/if}
        </div>
      </div>
    {/each}
  </div>
</section>

<style>
  /* As wide as its column (which has a set width, so long notes wrap instead of widening it), and the height the
     column leaves; the scale stretches with it. */
  .meter {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    background: var(--color-surface);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
  }

  /* Side by side when both show. */
  .readings.both {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-2);
  }

  .year {
    color: var(--color-text-muted);
    font-size: var(--text-sm);
    font-weight: var(--weight-regular);
  }

  .reading {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .band {
    color: var(--band);
    font-size: var(--text-xl);
    font-weight: var(--weight-bold);
  }

  /* Each on its bar's side of the card. */
  .both .reading:last-of-type {
    text-align: right;
  }

  /* Small enough for 2024's "Above High" on one line. */
  .both .band {
    font-size: var(--text-lg);
    white-space: nowrap;
  }

  /* One line, whatever it says, so nothing below it moves. */
  .xp {
    overflow: hidden;
    color: var(--color-text-muted);
    font-size: var(--text-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .scale {
    display: flex;
    gap: var(--space-2);
    flex: 1;
    min-height: var(--meter-height);
    padding: var(--space-2) 0;
  }

  /* The bars in the middle of the card, names and XP on both sides; the padding evens out the first marker's room. */
  .scale.both {
    justify-content: center;
    padding-right: calc(var(--space-1) + var(--space-2));
  }

  .bar {
    display: flex;
    /* Room on the left for the marker (its gap and width, below), so its point lines up with the band name above. */
    padding-left: calc(var(--space-1) + var(--space-2));
  }

  .track {
    position: relative;
    width: var(--space-6);
    background: var(--color-surface-sunken);
    border: var(--border-width) solid var(--color-border-strong);
    border-radius: var(--radius-sm);
  }

  .fill {
    position: absolute;
    inset: auto 0 0 0;
    border-radius: var(--radius-sm);
    background: var(--band);
  }

  .mark {
    position: absolute;
    left: -2px;
    right: -2px;
    border-top: 2px solid var(--color-text);
  }

  .band-label {
    position: absolute;
    left: calc(100% + var(--space-2));
    transform: translateY(50%);
    width: min-content; /* "Above High" on two lines */
    line-height: var(--leading-tight);
    font-size: var(--text-sm);
    color: var(--color-text-muted);
  }

  /* Left of the bar and its marker. */
  .band-label.left {
    left: auto;
    right: calc(100% + var(--space-1) + var(--space-2) + var(--space-1));
  }

  /* Level with its line, lined up with the band names (the mark sticks out 2px past the track). */
  .threshold {
    position: absolute;
    left: calc(100% + var(--space-2) - 2px);
    transform: translateY(-50%);
    white-space: nowrap;
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
    color: var(--color-text-muted);
  }

  .threshold.left {
    left: auto;
    right: calc(100% + var(--space-1) + var(--space-2) + var(--space-1) - 2px);
  }

  .band-label.current {
    color: var(--color-text);
    font-weight: var(--weight-bold);
  }

  .marker {
    position: absolute;
    right: calc(100% + var(--space-1));
    transform: translateY(50%);
    width: 0;
    height: 0;
    border-block: var(--space-2) solid transparent;
    border-left: var(--space-2) solid var(--color-text);
  }

  .warn {
    color: var(--color-danger);
  }
</style>
