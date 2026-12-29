<script lang="ts">
  // Run's first step (docs/Initiative): the players' initiative typed in, the monsters' rolled (with advantage or
  // disadvantage when asked), their labels and HP, and the order it all gives.
  import type { Snippet } from "svelte";
  import { rollDice } from "$lib/api/dice";
  import type { Combatant, Run } from "$lib/api/encounters";
  import { errorMessage } from "$lib/api/storage";
  import { strings } from "$lib/strings";
  import { signed } from "$lib/views/library/entries/format";
  import * as R from "./run";

  type Props = {
    name: string;
    run: Run;
    /** Changes the combatants; does nothing once the fight has started. */
    change: (fn: (c: Combatant) => Combatant) => void;
    onstart: (combatants: Combatant[]) => void;
    onerror: (message: string) => void;
    picture: (c: Combatant) => string | null;
    /** What a combatant's HP is rolled with; "" for none. */
    dice: (c: Combatant) => string;
    /** Under the header: what went wrong. */
    children: Snippet;
  };
  let { name, run, change, onstart, onerror, picture, dice, children }: Props = $props();
  const t = strings.encounters.run;
  const ts = t.setup;

  /** One row: a group sharing its roll, a member of a split group (`part`, from 1), or a single monster. */
  type Unit = { key: string; group: string; members: Combatant[]; size: number; part: number };
  type Mode = 1 | -1;

  let split = $state<Record<string, boolean>>({}); // by group
  let open = $state<Record<string, boolean>>({}); // by group
  let groupLabels = $state<Record<string, string>>({}); // by group; its members take it at Start
  let mode = $state<Record<string, Mode | 0>>({}); // by unit
  /** How a unit's number came about, when there is something to say: both dice, or typed. */
  let got = $state<Record<string, { mode: Mode; both: number[] } | "typed" | undefined>>({});

  const players = $derived(run.combatants.filter((c) => c.kind === "character"));
  const units = $derived.by(() => {
    const groups = new Map<string, Combatant[]>();
    for (const c of run.combatants) if (c.kind !== "character") groups.set(c.group, [...(groups.get(c.group) ?? []), c]);
    return [...groups].flatMap(([group, members]): Unit[] =>
      split[group]
        ? members.map((m, i) => ({ key: m.id, group, members: [m], size: members.length, part: i + 1 }))
        : [{ key: group, group, members, size: members.length, part: 0 }],
    );
  });

  /** The order the fight starts in, as rolled so far: a split group's members have no group, so each has its own turn. */
  const order = $derived(R.inOrder(run.combatants.map((c) => (split[c.group] ? { ...c, group: "" } : c))));
  const turns = $derived(R.turns(order));
  const missing = $derived(run.combatants.filter((c) => c.initiative === null).length);
  const ready = $derived(missing === 0 && run.combatants.length > 0);

  const start = () => onstart(order.map((c) => ({ ...c, label: c.label || groupLabels[c.group] || "" })));

  // ---- Initiative --------------------------------------------------------------------------------
  async function roll(list: Unit[]) {
    try {
      const rolls = await Promise.all(
        list.map(async (u) => {
          const m: Mode | 0 = mode[u.key] ?? 0;
          return { u, m, roll: await rollDice(R.initiativeNotation(u.members[0].initiativeBonus, m)) };
        }),
      );
      const totals = new Map(rolls.flatMap(({ u, roll }) => u.members.map((c) => [c.id, roll.total] as const)));
      for (const { u, m, roll } of rolls) got[u.key] = m ? { mode: m, both: roll.dice.map((d) => d.value) } : undefined;
      change((c) => (totals.has(c.id) ? { ...c, initiative: totals.get(c.id)! } : c));
    } catch (e) {
      onerror(t.rollError(errorMessage(e)));
    }
  }

  /** Typed over, once the field is left (so the order doesn't jump on every digit). A player's can be emptied; anything
   * else that is no number changes nothing. */
  function typeInitiative(input: HTMLInputElement, members: Combatant[], key?: string) {
    const text = input.value.trim();
    const n = /^[+-]?\d+$/.test(text) ? Number(text) : null;
    if ((n !== null && Math.abs(n) <= R.MAX_NUMBER) || (text === "" && !key)) {
      const ids = members.map((m) => m.id);
      if (key) got[key] = "typed";
      change((c) => (ids.includes(c.id) ? { ...c, initiative: n } : c));
      input.value = n === null ? "" : String(n);
    } else input.value = String(members[0].initiative ?? "");
  }

  const leaveOnEnter = (e: KeyboardEvent) => e.key === "Enter" && (e.currentTarget as HTMLElement).blur();

  function pickMode(list: Unit[], m: Mode, on: boolean) {
    for (const u of list) mode[u.key] = on ? 0 : m;
  }

  /** Splits a group (one initiative each, rolled as the group was; its label goes to the members without their own) or
   * puts it back together (rolled again). */
  function toggleSplit(u: Unit) {
    const on = !split[u.group];
    if (on) {
      for (const m of u.members) mode[m.id] = mode[u.key] ?? 0;
      const label = groupLabels[u.group] ?? "";
      change((c) => (c.group === u.group ? { ...c, label: c.label || label } : c));
      delete groupLabels[u.group];
    }
    split[u.group] = on;
    open[u.group] = false;
    void roll(units.filter((x) => x.group === u.group));
  }

  /** Under the name: the modifier, how the number came about, and the members' labels. */
  function subLine(u: Unit): string {
    const how = got[u.key];
    const m = mode[u.key];
    return [
      ts.modifier(signed(u.members[0].initiativeBonus)),
      how === "typed" ? ts.typed : how ? ts.rolled(how.both.join(ts.and)) : "",
      m && (how === "typed" || how?.mode !== m) ? ts.rerollFor(m) : "",
      ...(u.members.length > 1 ? u.members.map((c) => c.label) : []),
    ]
      .filter(Boolean)
      .join(", ");
  }

  // ---- HP and labels -----------------------------------------------------------------------------
  const setLabel = (c: Combatant, text: string) => change((x) => (x.id === c.id ? { ...x, label: text.trim() } : x));

  /** Current and max HP. Empty or out of range changes nothing, and the field shows the HP kept. */
  function setHp(c: Combatant, input: HTMLInputElement) {
    const v = /^\d+$/.test(input.value.trim()) ? Number(input.value) : 0;
    if (v >= 1 && v <= R.MAX_NUMBER) change((x) => (x.id === c.id ? { ...x, hp: v, maxHp: v } : x));
    input.value = v >= 1 && v <= R.MAX_NUMBER ? String(v) : c.maxHp ? String(c.maxHp) : "";
  }

  /** Rolls each member its own HP. */
  let rollingHp = $state(false);
  async function rollHp(u: Unit) {
    rollingHp = true;
    try {
      const rolls = await Promise.all(u.members.map((m) => rollDice(dice(m))));
      const hp = new Map(u.members.map((m, i) => [m.id, Math.min(R.MAX_NUMBER, Math.max(1, rolls[i].total))]));
      change((c) => (hp.has(c.id) ? { ...c, hp: hp.get(c.id)!, maxHp: hp.get(c.id)! } : c));
    } catch (e) {
      onerror(t.rollError(errorMessage(e)));
    } finally {
      rollingHp = false;
    }
  }

  /** A group's HP added up; "–" when unknown. */
  const hpText = (u: Unit) => String(u.members.reduce((sum, m) => sum + m.maxHp, 0) || "–");
</script>

{#snippet hex(c: Combatant, large = false)}
  {@const src = picture(c)}
  {#if src}
    <img class="hex" class:large {src} alt="" />
  {:else}
    <span class="hex" class:large aria-hidden="true">{c.name.charAt(0)}</span>
  {/if}
{/snippet}

<!-- + and −: roll with advantage or disadvantage. -->
{#snippet modes(list: Unit[], who: string)}
  <span class="modes">
    {#each [1, -1] as const as m (m)}
      {@const on = list.every((u) => mode[u.key] === m)}
      <button class="dice" class:dis={m < 0} aria-pressed={on} aria-label={ts.modeFor(m, who)} title={ts.mode(m)} onclick={() => pickMode(list, m, on)}>{m > 0 ? "+" : "−"}</button>
    {/each}
  </span>
{/snippet}

{#snippet hpField(c: Combatant)}
  <input
    class="text-field dice hp"
    type="text"
    inputmode="numeric"
    autocomplete="off"
    placeholder="–"
    aria-label={t.hpOf(c.name)}
    value={c.maxHp || ""}
    onchange={(e) => setHp(c, e.currentTarget)}
  />
{/snippet}

<div class="screen">
  <div class="page">
    <header>
      <h1>{name}</h1>
      <button class="btn btn-primary" disabled={!ready} title={missing > 0 ? t.missing(missing) : undefined} onclick={start}>{t.begin}</button>
    </header>
    {@render children()}

    {#if run.combatants.length === 0}
      <p class="muted">{t.nobody}</p>
    {:else}
      <div class="columns">
        <div class="fields">
          {#if players.length > 0}
            <section aria-labelledby="players-title">
              <h2 id="players-title">{ts.players}</h2>
              <div class="players">
                {#each players as c (c.id)}
                  <label class="player" title="{c.name} ({ts.modifier(signed(c.initiativeBonus))})">
                    <input
                      class="text-field dice init"
                      class:empty={c.initiative === null}
                      type="text"
                      inputmode="numeric"
                      autocomplete="off"
                      placeholder="–"
                      aria-label={t.initiativeOf(c.name)}
                      value={c.initiative ?? ""}
                      onchange={(e) => typeInitiative(e.currentTarget, [c])}
                      onkeydown={leaveOnEnter}
                    />
                    {@render hex(c)}
                    <strong>{c.name}</strong>
                  </label>
                {/each}
              </div>
            </section>
          {/if}

          {#if units.length > 0}
            <section aria-labelledby="monsters-title">
              <div class="monsters-head">
                <h2 id="monsters-title">{ts.monsters}</h2>
                <div class="roll-all">
                  <button class="btn" onclick={() => roll(units)}><i class="ti ti-dice-5" aria-hidden="true"></i>{t.reroll}</button>
                  {@render modes(units, ts.allMonsters)}
                </div>
              </div>
              <ul class="monsters">
                {#each units as u (u.key)}
                  {@const first = u.members[0]}
                  {@const who = R.groupName(u.members)}
                  {@const single = u.members.length === 1}
                  {@const hpDice = dice(first)}
                  {@const isOpen = !single && !!open[u.group]}
                  <li>
                    <div class="monster">
                      <div class="rolling">
                        <input
                          class="text-field dice init"
                          class:empty={first.initiative === null}
                          type="text"
                          inputmode="numeric"
                          autocomplete="off"
                          placeholder="–"
                          aria-label={t.initiativeOf(who)}
                          value={first.initiative ?? ""}
                          onchange={(e) => typeInitiative(e.currentTarget, u.members, u.key)}
                          onkeydown={leaveOnEnter}
                        />
                        <button class="icon-btn die" aria-label={t.rerollOne(who)} onclick={() => roll([u])}><i class="ti ti-dice-5" aria-hidden="true"></i></button>
                        {@render modes([u], who)}
                      </div>
                      {@render hex(first, true)}
                      <div class="who">
                        <div class="name">
                          <strong>{who}</strong>
                          {#if u.size > 1}
                            <button class="chip dice" aria-pressed={u.part > 0} aria-label={ts.splitOf(who)} title={u.part ? ts.join : ts.split} onclick={() => toggleSplit(u)}>
                              {u.part ? `${u.part}/${u.size}` : `×${u.size}`}
                            </button>
                          {/if}
                          {#if first.ally}<span class="ally">{t.ally}</span>{/if}
                        </div>
                        <div class="sub">{subLine(u)}</div>
                      </div>
                      <input
                        class="text-field label-field"
                        maxlength="40"
                        autocomplete="off"
                        placeholder={t.labelHint}
                        aria-label={t.labelOf(who)}
                        value={single ? first.label : (groupLabels[u.group] ?? "")}
                        onchange={(e) => (single ? setLabel(first, e.currentTarget.value) : (groupLabels[u.group] = e.currentTarget.value.trim()))}
                      />
                      <div class="hp-side">
                        {#if single}
                          <!-- Looks like a group's HP; the shade on hover says it can be typed over. -->
                          <label class="hp-value" title={t.setupHp}>
                            <i class="ti ti-heart" aria-hidden="true"></i>
                            {@render hpField(first)}
                          </label>
                        {:else}
                          <button class="hp-value dice" aria-expanded={isOpen} aria-label={ts.hpAndLabels(who, hpText(u))} onclick={() => (open[u.group] = !isOpen)}>
                            <i class="ti ti-heart" aria-hidden="true"></i>
                            <span>{hpText(u)}</span>
                            <i class="ti {isOpen ? 'ti-chevron-up' : 'ti-chevron-down'}" aria-hidden="true"></i>
                          </button>
                        {/if}
                        <!-- A group: each member its own roll. -->
                        <button
                          class="icon-btn die"
                          aria-label={hpDice ? ts.rollHpWith(who, hpDice) : ts.noHitDice(who)}
                          title={hpDice || ts.fixedHp}
                          disabled={!hpDice || rollingHp}
                          onclick={() => rollHp(u)}
                        >
                          <i class="ti ti-dice-5" aria-hidden="true"></i>
                        </button>
                      </div>
                    </div>
                    {#if isOpen}
                      <div class="members">
                        {#each u.members as m (m.id)}
                          <div class="member">
                            <input
                              class="text-field label-field"
                              maxlength="40"
                              autocomplete="off"
                              placeholder={m.name}
                              aria-label={t.labelOf(m.name)}
                              value={m.label}
                              onchange={(e) => setLabel(m, e.currentTarget.value)}
                            />
                            {@render hpField(m)}
                            <span class="muted" aria-hidden="true">{t.setupHp}</span>
                          </div>
                        {/each}
                      </div>
                    {/if}
                  </li>
                {/each}
              </ul>
            </section>
          {/if}
        </div>

        <section class="order" aria-labelledby="order-title">
          <h2 id="order-title">{t.order}</h2>
          <ol>
            {#each turns as members (members[0].id)}
              {@const c = members[0]}
              {@const label = members.length > 1 ? groupLabels[c.group] : c.label}
              <li class:waiting={c.initiative === null}>
                <span class="dice number">{c.initiative ?? "–"}</span>
                {@render hex(c)}
                <span class="turn-name">
                  <strong>{R.groupName(members)}</strong>
                  {#if label}<span class="sub">{label}</span>{/if}
                </span>
              </li>
            {/each}
          </ol>
        </section>
      </div>
    {/if}
  </div>
</div>

<style>
  /* The layout follows the screen's own width, beside the sidebar. */
  .screen {
    height: 100%;
    container-type: inline-size;
  }

  /* Nothing goes below the fold: the fields and the order each scroll inside. */
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    height: 100%;
    max-width: var(--wizard-content-width);
    margin: 0 auto;
    padding: var(--space-6) var(--space-6) var(--space-5);
  }

  header {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-4);
    background: var(--color-bg);
  }

  h1 {
    flex: 1 1 var(--tile-min-width);
    margin: 0;
    font: var(--text-h1);
    letter-spacing: var(--tracking-tight);
    overflow-wrap: anywhere;
  }

  h2 {
    margin: 0;
    font: var(--text-h2);
  }

  ul,
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .columns {
    display: flex;
    flex: 0 1 auto;
    align-items: stretch;
    gap: var(--space-6);
    min-height: 0;
  }

  /* The padding keeps the focus rings inside the scrolling column. */
  .fields {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    gap: var(--space-7);
    min-width: 0;
    margin: 0 calc(-1 * var(--space-1));
    padding: var(--space-1);
    overflow-y: auto;
  }

  .hex {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--roster-badge-width);
    height: var(--roster-badge-height);
    clip-path: polygon(25% 0, 75% 0, 100% 50%, 75% 100%, 25% 100%, 0 50%);
    background: var(--color-border);
    color: var(--color-text);
    font-weight: var(--weight-bold);
    object-fit: cover;
  }

  .hex.large {
    width: var(--setup-hex-width);
    height: var(--setup-hex-height);
  }

  .text-field {
    min-height: var(--setup-control-height);
    border-radius: var(--radius-sm);
  }

  .init,
  .hp {
    flex: none;
    padding: 0 var(--space-1);
    text-align: center;
  }

  .init {
    width: var(--setup-init-width);
    min-height: var(--control-height-lg);
    font-size: var(--text-xl);
    font-weight: var(--weight-bold);
  }

  /* Still to fill in. */
  .init.empty {
    border: var(--border-width-thick) solid var(--color-accent);
  }

  .hp {
    width: var(--setup-hp-width);
    font-size: var(--text-md);
  }

  /* ---- Players ---- */
  .players {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, var(--setup-player-width)), 1fr));
    gap: var(--space-2) var(--space-6);
    margin-top: var(--space-3);
  }

  .player {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .player .init {
    width: var(--setup-player-init-width);
    min-height: var(--setup-control-height);
    font-size: var(--text-lg);
  }

  .player strong {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* ---- Monsters ---- */
  .monsters-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
  }

  .roll-all {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .roll-all .btn {
    min-height: var(--setup-control-height);
  }

  .roll-all .ti {
    font-size: var(--icon-size);
  }

  .monsters > li {
    padding: var(--space-3) 0;
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .monster {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }

  .rolling {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-1);
  }

  .die {
    width: var(--control-height);
    height: var(--setup-control-height);
  }

  .die .ti {
    font-size: var(--icon-size-lg);
  }

  .die:disabled {
    color: var(--color-border);
    cursor: not-allowed;
  }

  .die:hover:not(:disabled),
  label.hp-value:hover,
  label.hp-value:focus-within {
    background: var(--color-surface-sunken);
  }

  .modes {
    display: flex;
    flex: none;
    flex-direction: column;
    width: var(--setup-mode-width);
    height: var(--control-height-lg);
    border: var(--border-width) solid var(--color-border-strong);
    border-radius: var(--radius-md);
  }

  .modes button {
    flex: 1 1 0;
    padding: 0;
    border: none;
    border-radius: var(--radius-md) var(--radius-md) 0 0;
    background: none;
    color: var(--color-text-muted);
    font-size: var(--text-md);
    font-weight: var(--weight-bold);
    line-height: 1;
    cursor: pointer;
  }

  .modes .dis {
    border-top: var(--border-width) solid var(--color-border-strong);
    border-radius: 0 0 var(--radius-md) var(--radius-md);
  }

  .modes button[aria-pressed="true"] {
    background: var(--color-accent);
    color: var(--color-accent-text);
  }

  .modes .dis[aria-pressed="true"] {
    background: var(--ember);
    color: var(--on-fill);
  }

  .who {
    flex: 1 1 var(--setup-name-min);
    min-width: 0;
  }

  /* On one line: a long name wraps, its ×3 stays beside it. */
  .name {
    display: flex;
    align-items: center;
    column-gap: var(--space-2);
  }

  .name strong {
    font-size: var(--text-lg);
    overflow-wrap: anywhere;
  }

  .chip {
    flex: none;
    height: var(--space-6);
    padding: 0 var(--space-2);
    border: var(--border-width) solid var(--color-border-strong);
    border-radius: var(--radius-md);
    background: none;
    color: var(--color-text);
    font-weight: var(--weight-bold);
    cursor: pointer;
  }

  .chip:hover {
    background: var(--color-surface-sunken);
  }

  .chip[aria-pressed="true"] {
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-accent-text);
  }

  .ally {
    color: var(--color-accent);
    font: var(--text-body-sm);
    font-weight: var(--weight-bold);
  }

  .sub {
    display: block;
    color: var(--color-text-muted);
    font: var(--text-body-sm);
    overflow-wrap: anywhere;
  }

  .monster > .label-field {
    flex: none;
    width: var(--setup-label-width);
    min-height: var(--control-height-sm);
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
  }

  .hp-side {
    display: flex;
    flex: none;
    align-items: center;
    width: var(--setup-hp-col);
    margin-left: auto;
  }

  .hp-side .ti-heart,
  .hp-side .ti-chevron-up,
  .hp-side .ti-chevron-down {
    color: var(--color-text-muted);
    font-size: var(--icon-size);
  }

  .hp-side .die {
    flex: none;
    margin-left: auto;
  }

  .hp-value {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-1);
    height: var(--setup-control-height);
    padding: 0 var(--space-1);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: var(--color-text);
    font-size: var(--text-md);
    cursor: pointer;
  }

  .hp-value .hp {
    flex: 1;
    width: 0;
    min-height: 0;
    padding: 0;
    border: none;
    background: none;
    text-align: left;
  }

  label.hp-value {
    cursor: text;
  }

  .hp-value span {
    flex: 1;
    text-align: left;
    white-space: nowrap;
  }

  .members {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, var(--setup-member-width)), 1fr));
    gap: var(--space-3) var(--space-4);
    margin-top: var(--space-3);
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--color-surface);
  }

  .member {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font: var(--text-body-sm);
  }

  .member .text-field {
    background: var(--color-bg);
  }

  .member .label-field {
    flex: 1 1 0;
    min-width: 0;
    font: var(--text-body);
  }

  .muted {
    color: var(--color-text-muted);
  }

  /* ---- The order ---- */
  .order {
    flex: 0 0 clamp(var(--setup-order-min), 25cqw, var(--setup-order-width));
    align-self: flex-start;
    max-height: 100%;
    padding: var(--space-4);
    overflow-y: auto;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
  }

  .order ol {
    margin-top: var(--space-2);
  }

  .order li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) 0;
  }

  .order .waiting {
    color: var(--color-text-muted);
  }

  .number {
    flex: none;
    min-width: var(--space-7);
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
    text-align: right;
  }

  .turn-name {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  /* A narrow screen: the order under the fields, the whole page scrolling; Start stays in view. */
  @container (max-width: 1020px) {
    .page {
      height: auto;
    }

    header {
      position: sticky;
      z-index: 1;
      top: 0;
    }

    .columns {
      flex-direction: column;
    }

    .fields {
      flex: none;
      overflow: visible;
    }

    .order {
      flex: none;
      align-self: stretch;
      max-height: none;
    }
  }
</style>
