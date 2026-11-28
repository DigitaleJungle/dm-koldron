<script lang="ts">
  // Notes, newest first: a field to add one, and each note with a pencil (its text becomes a field: Enter or leaving it
  // keeps the change, Escape or an empty field puts back what was there) and a cross that removes it. The session's
  // notes and a scene's, in Run session and on Session prep.
  import { tick } from "svelte";
  import type { LogEntry } from "$lib/api/sessions";
  import { strings } from "$lib/strings";

  let { notes = $bindable(), label }: { notes: LogEntry[]; label: string } = $props();

  const t = strings.sessions.live;
  const uid = $props.id();
  let note = $state("");
  /** The note being edited (its place) and its text so far. */
  let editing = $state<{ at: number; text: string } | null>(null);
  let field: HTMLInputElement | undefined = $state();

  function add(ev: SubmitEvent) {
    ev.preventDefault();
    const text = note.trim();
    if (!text) return;
    notes.unshift({ at: Date.now(), text });
    note = "";
  }

  async function edit(i: number) {
    editing = { at: i, text: notes[i].text };
    await tick();
    field?.select();
  }

  /** `refocus`: back to the note's pencil (not when the focus left for somewhere else). */
  async function endEdit(keep: boolean, refocus = true) {
    if (!editing) return;
    const { at, text } = editing;
    editing = null;
    if (keep && text.trim() && notes[at]) notes[at].text = text.trim();
    if (!refocus) return;
    await tick();
    document.getElementById(`note-edit-${uid}-${at}`)?.focus();
  }
</script>

<form class="note-form" onsubmit={add}>
  <input class="text-field" bind:value={note} maxlength="2000" autocomplete="off" placeholder={t.notePlaceholder} aria-label={t.newNote} />
  <button class="btn" type="submit" disabled={!note.trim()}>{t.addNote}</button>
</form>
{#if notes.length > 0}
  <ol class="log" aria-label={label}>
    {#each notes as entry, i (i)}
      <li>
        {#if editing?.at === i}
          <input
            bind:this={field}
            class="text-field note-text"
            bind:value={editing.text}
            maxlength="2000"
            autocomplete="off"
            aria-label={t.noteField}
            onkeydown={(ev) => {
              if (ev.key === "Enter") endEdit(true);
              else if (ev.key === "Escape") {
                ev.stopPropagation();
                endEdit(false);
              }
            }}
            onblur={() => endEdit(true, false)}
          />
        {:else}
          <span class="note-text">{entry.text}</span>
          <button id="note-edit-{uid}-{i}" class="icon-btn" aria-label={t.editNote(entry.text)} onclick={() => edit(i)}>
            <i class="ti ti-pencil" aria-hidden="true"></i>
          </button>
        {/if}
        <button class="icon-btn" aria-label={t.removeNote(entry.text)} onclick={() => notes.splice(i, 1)}>
          <i class="ti ti-x" aria-hidden="true"></i>
        </button>
      </li>
    {/each}
  </ol>
{/if}

<style>
  .note-form {
    display: flex;
    gap: var(--space-2);
  }

  .note-form input {
    flex: 1;
    min-width: 0;
  }

  .log {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .log li {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .note-text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>
