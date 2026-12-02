// @vitest-environment jsdom
import { Editor } from "@tiptap/core";
import { describe, expect, it } from "vitest";
import { TextSelection } from "@tiptap/pm/state";
import { cellStep, editorExtensions } from "./editorSchema";
import { cleanHtml, isEmpty, tagsIn } from "./richtext";

const goblin = '<a data-kind="monsters" data-pack="srd" data-index="goblin">Goblin</a>';
const table = '<table><tbody><tr><th colspan="2" colwidth="120,0">Loot</th></tr><tr><td>Ring<br>Gold</td><td>Bell</td></tr></tbody></table>';

/** A stored note opened in the editor and saved again, as RichText.svelte does. */
function roundTrip(stored: string): string {
  const editor = new Editor({ element: document.createElement("div"), extensions: editorExtensions(true, { items: () => [] }), content: cleanHtml(stored) });
  const saved = cleanHtml(editor.getHTML());
  editor.destroy();
  return saved;
}

describe("cleanHtml", () => {
  it("keeps the allowed tags, a tag's data, and a cell's spans and widths, and nothing else", () => {
    const dirty = `<p onclick="x()" style="color:red">Meet ${goblin.replace("<a ", '<a href="https://evil" ')}</p><script>x()</script>`;
    expect(cleanHtml(dirty)).toBe(`<p>Meet ${goblin}</p>`);
    expect(cleanHtml(table.replace("<td>Bell", '<td onclick="x()" colwidth="9e9" rowspan="1">Bell'))).toBe(table);
    expect(cleanHtml('<table><tr><td colwidth="80" colspan="x" title="t">a</td></tr></table>')).toBe('<table><tbody><tr><td colwidth="80">a</td></tr></tbody></table>');
  });

  it("gives a tag its address and a cell its width only when shown", () => {
    const shown = cleanHtml(`<p>${goblin}</p>${table}`, { links: true });
    expect(shown).toContain('href="');
    expect(shown).toContain('style="width: 120px"');
    expect(cleanHtml('<table><tr><td colwidth="0">a</td></tr></table>', { links: true })).not.toContain("style");
  });

  it("makes a shown table as wide as its columns only when every column has a width", () => {
    expect(cleanHtml('<table><tr><td colwidth="80">a</td><td colspan="2" colwidth="40,60">b</td></tr></table>', { links: true })).toContain(
      '<table style="width: 180px">',
    );
    expect(cleanHtml(table, { links: true })).toContain("<table>"); // its merged cell has a column without a width
    expect(cleanHtml('<table><tr><td colwidth="80">a</td></tr></table>')).toContain("<table>"); // stored: no style
  });

  it("keeps a centre or right alignment on paragraphs and headings, and no other style", () => {
    expect(cleanHtml('<p style="text-align: center; color: red">a</p><h2 style="text-align: right">b</h2><p style="text-align: left">c</p>')).toBe(
      '<p style="text-align: center">a</p><h2 style="text-align: right">b</h2><p>c</p>',
    );
    expect(cleanHtml('<li style="text-align: center">a</li>')).toBe("<li>a</li>");
  });

  it("reads older plain-text notes as text with their line breaks", () => {
    expect(cleanHtml("1 < 2\nand more")).toBe("1 &lt; 2<br>and more");
    expect(isEmpty("<p><br></p>")).toBe(true);
  });
});

describe("the editor", () => {
  it("keeps a tag, boxed text and a table with merged cells and widths through opening and saving", () => {
    const saved = roundTrip(`<p>Meet ${goblin}</p><h2 style="text-align: center">Title</h2><blockquote><p>Read aloud</p></blockquote>${table}`);
    expect(saved).toContain('<h2 style="text-align: center">Title</h2>');
    expect(saved).toContain(`<p>Meet ${goblin}`);
    expect(saved).toContain("<blockquote><p>Read aloud</p></blockquote>");
    expect(saved).toContain(table);
  });

  it("opens an older plain-text note as one paragraph with its line breaks", () => {
    expect(roundTrip("Line one\nLine two")).toBe("<p>Line one<br>Line two</p>");
  });
});

describe("markdown fields", () => {
  /** A pack text opened in the editor and saved again, as RichText.svelte does with `markdown`. */
  function markdownTrip(stored: string): string {
    const editor = new Editor({ element: document.createElement("div"), extensions: editorExtensions(true, { items: () => [] }, true), content: stored, contentType: "markdown" });
    const saved = editor.getMarkdown();
    editor.destroy();
    return saved;
  }

  it("keeps headings, bold, italic, lists, boxed text and tables", () => {
    const text = "## The city\n\nA **big** and *old* place.\n\n- Gate\n- Keep\n\n> Read aloud.\n\n| Loot | Value |\n| --- | --- |\n| Ring | 5 gp |";
    const saved = markdownTrip(text);
    for (const part of ["## The city", "A **big** and *old* place.", "- Keep", "> Read aloud.", "| Ring | 5 gp  |"]) expect(saved).toContain(part);
    expect(markdownTrip(saved)).toBe(saved); // saving again changes nothing
  });

  it("keeps a table cell to one line", () => {
    const editor = new Editor({ element: document.createElement("div"), extensions: editorExtensions(true, { items: () => [] }, true), content: cleanHtml(table) });
    const saved = editor.getMarkdown();
    editor.destroy();
    expect(markdownTrip(saved)).toBe(saved);
    expect(saved).toContain("Bell");
    expect(saved).not.toContain("<br>");
  });

  it("keeps a tag as a link to its entry, and any other link as its text", () => {
    const text = "Cast [Fireball](koldron:spells/srd/fireball) at the [Tomb \\[old\\]](koldron:monsters/my-book/tomb.2), see [the site](https://e).";
    const saved = markdownTrip(text);
    expect(saved).toBe("Cast [Fireball](koldron:spells/srd/fireball) at the [Tomb \\[old\\]](koldron:monsters/my-book/tomb.2), see the site.");
    expect(markdownTrip(saved)).toBe(saved);
  });
});

describe("NPC and location tags", () => {
  const npc = '<a data-kind="npc" data-index="n-1" data-campaign="c1">Mara</a>';

  it("keeps a world tag with its campaign, and drops one without", () => {
    expect(cleanHtml(npc)).toBe(npc);
    expect(cleanHtml('<a data-kind="location" data-index="l-1">Keep</a>')).toBe("Keep");
  });

  it("shows a world tag focusable, without an address", () => {
    expect(cleanHtml(npc, { links: true })).toBe('<a data-kind="npc" data-index="n-1" data-campaign="c1" tabindex="0">Mara</a>');
  });

  it("lists a note's tags once each, in order", () => {
    expect(tagsIn(`<p>${npc} meets ${goblin}, then ${npc} again.</p>`)).toEqual([
      { kind: "npc", pack: "", index: "n-1", campaign: "c1", label: "Mara" },
      { kind: "monsters", pack: "srd", index: "goblin", campaign: null, label: "Goblin" },
    ]);
    expect(tagsIn("")).toEqual([]);
  });

  it("keeps a world tag through the editor", () => {
    expect(roundTrip(`<p>${npc}</p>`)).toBe(`<p>${npc}</p>`);
  });
});

describe("arrow keys at a table cell's edge", () => {
  // Before | A B | C D | After: a cell holds its text itself, so each cell's text is its own textblock.
  const doc = "<p>Before</p><table><tbody><tr><td>A</td><td>B</td></tr><tr><td>C</td><td>D</td></tr></tbody></table><p>After</p>";
  const editor = new Editor({ element: document.createElement("div"), extensions: editorExtensions(true, { items: () => [] }), content: doc });
  const posOf = (text: string) => {
    let at = -1;
    editor.state.doc.descendants((node, pos) => void (node.isText && node.text === text && at < 0 && (at = pos)));
    return at;
  };
  /** The text the cursor lands in after the step from `text` (at its start or end). */
  const step = (text: string, end: boolean, axis: "horiz" | "vert", dir: 1 | -1) => {
    const state = editor.state.apply(editor.state.tr.setSelection(TextSelection.create(editor.state.doc, posOf(text) + (end ? text.length : 0))));
    return cellStep(state, axis, dir)?.$head.parent.textContent;
  };

  it("moves to the next cell across and down, and out of the table past its edges", () => {
    expect(step("A", true, "horiz", 1)).toBe("B");
    expect(step("B", true, "horiz", 1)).toBe("C"); // the end of a row: the next row's first cell
    expect(step("B", false, "horiz", -1)).toBe("A");
    expect(step("A", false, "vert", 1)).toBe("C");
    expect(step("D", false, "vert", -1)).toBe("B");
    expect(step("A", false, "vert", -1)).toBe("Before");
    expect(step("D", true, "vert", 1)).toBe("After");
    expect(step("D", true, "horiz", 1)).toBe("After");
  });

  it("leaves the keys alone outside a table", () => {
    expect(step("Before", true, "vert", 1)).toBeUndefined();
  });
});
