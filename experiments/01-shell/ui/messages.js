/**
 * file: experiments/01-shell/ui/messages.js
 * importable: yes
 *
 * Create a list with messages(box) and call its add method with an array of texts.
 *
 * description: Keeps every message in memory but draws only the groups near the visible part.
 */

// NOTE: A group that leaves the screen keeps its last height, the scroll bar stays honest.
// A group above the reader can turn out taller or shorter than expected, the scroll position
// is corrected in the same step so the text under the eye does not move.

const GROUP = 40, GUESS = 90;

export function messages(box) {
  const groups = [];

  function draw(group) {
    const part = document.createDocumentFragment();
    for (const { text, mine } of group.items.slice(group.el.childElementCount)) {
      const el = document.createElement("div");
      if (mine) el.className = "ben";
      el.textContent = text;
      part.append(el);
    }
    group.el.append(part);
    group.el.style.height = "";
    group.drawn = true;
  }

  const watcher = new IntersectionObserver((entries) => {
    const top = box.scrollTop, shown = entries.filter((e) => e.isIntersecting).map((e) => e.target.group).filter((g) => !g.drawn);
    // All positions are read before anything is written, mixing them would force many layouts.
    const away = entries.filter((e) => !e.isIntersecting && e.target.group.drawn).map((e) => [e.target.group, e.target.offsetHeight]);
    const before = shown.map((g) => [g, g.el.offsetHeight, g.el.offsetTop - box.offsetTop]);
    for (const [group, height] of away) {
      group.el.replaceChildren();
      group.el.style.height = `${height}px`;
      group.drawn = false;
    }
    shown.forEach(draw);
    let shift = 0;
    for (const [group, height, start] of before) if (start + height <= top) shift += group.el.offsetHeight - height;
    if (shift) box.scrollTop = top + shift;
  }, { root: box, rootMargin: "1600px 0px" });

  return {
    count: () => groups.reduce((sum, g) => sum + g.items.length, 0),
    add(texts, first = true) {
      texts.forEach((text, i) => {
        let group = groups.at(-1);
        if (!group || group.items.length === GROUP) {
          group = { items: [], el: document.createElement("section"), drawn: false };
          group.el.group = group;
          groups.push(group);
          box.append(group.el);
          watcher.observe(group.el);
        }
        group.items.push({ text, mine: i % 2 === 0 === first });
        if (!group.drawn) group.el.style.height = `${group.items.length * GUESS}px`;
      });
      const last = groups.at(-1);
      if (last.drawn) draw(last);
    },
  };
}
