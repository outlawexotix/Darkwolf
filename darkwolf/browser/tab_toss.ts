type Sample = {x: number, y: number, time: number};
type Card = {
  element: HTMLElement;
  x: number;
  y: number;
  vx: number;
  vy: number;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
};
type Grab = {card: Card, pointer: number, x: number, y: number, startX: number, startY: number, moved: boolean, samples: Sample[]};
const limit = (n: number, min: number, max: number) => Math.max(min, Math.min(max, n));

/** Let tab cards keep their normal click action while supporting a drag and toss. */
export class TabToss {
  private readonly cards = new Map<HTMLElement, Card>();
  private spatial = false;
  private grab: Grab|null = null;
  private suppressed: HTMLElement|null = null;
  private frame = 0;
  private time = 0;

  constructor(private readonly stage: HTMLElement) {
    stage.addEventListener('pointerdown', e => this.down(e), true);
    stage.addEventListener('pointermove', e => this.move(e), true);
    stage.addEventListener('pointerup', e => this.up(e, true), true);
    stage.addEventListener('pointercancel', e => this.up(e, false), true);
    stage.addEventListener('lostpointercapture', e => this.up(e, false), true);
    stage.addEventListener('click', e => {
      if (this.suppressed && e.target instanceof Node && this.suppressed.contains(e.target)) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
      this.suppressed = null;
    }, true);
    window.addEventListener('blur', () => this.finish(false));
  }

  setSpatial(spatial: boolean) {
    if (this.spatial === spatial) return;
    this.spatial = spatial;
    if (spatial) return;
    this.finish(false);
    cancelAnimationFrame(this.frame);
    this.frame = 0;
    this.time = 0;
    for (const card of this.cards.values()) this.clear(card);
    this.cards.clear();
    this.suppressed = null;
  }

  private down(e: PointerEvent) {
    if (!this.spatial || this.grab || e.button !== 0 || !(e.target instanceof Element)) return;
    const element = e.target.closest<HTMLElement>('#deck [role=option], #hub-card');
    if (!element || !this.stage.contains(element)) return;
    e.stopImmediatePropagation();
    const rect = element.getBoundingClientRect(), stage = this.stage.getBoundingClientRect();
    const card = this.cards.get(element) ?? {element, x: 0, y: 0, vx: 0, vy: 0, minX: 0, maxX: 0, minY: 0, maxY: 0};
    card.minX = Math.min(0, stage.left - rect.left + card.x);
    card.maxX = Math.max(0, stage.right - rect.right + card.x);
    card.minY = Math.min(0, stage.top - rect.top + card.y);
    card.maxY = Math.max(0, stage.bottom - rect.bottom + card.y);
    card.vx = card.vy = 0;
    this.cards.set(element, card);
    this.grab = {card, pointer: e.pointerId, x: e.clientX, y: e.clientY, startX: card.x, startY: card.y,
      moved: false, samples: [{x: e.clientX, y: e.clientY, time: e.timeStamp}]};
    element.setPointerCapture(e.pointerId);
  }

  private move(e: PointerEvent) {
    const grab = this.grab;
    if (!grab || grab.pointer !== e.pointerId) return;
    e.stopImmediatePropagation();
    const dx = e.clientX - grab.x, dy = e.clientY - grab.y;
    if (!grab.moved && Math.hypot(dx, dy) < 5) return;
    e.preventDefault();
    grab.moved = true;
    const card = grab.card;
    card.element.classList.add('card-held');
    card.x = limit(grab.startX + dx, card.minX, card.maxX);
    card.y = limit(grab.startY + dy, card.minY, card.maxY);
    grab.samples.push({x: e.clientX, y: e.clientY, time: e.timeStamp});
    while (grab.samples.length > 2 && e.timeStamp - grab.samples[1]!.time > 150) grab.samples.shift();
    grab.samples = grab.samples.slice(-12);
    this.paint(card);
  }

  private up(e: PointerEvent, toss: boolean) {
    if (!this.grab || this.grab.pointer !== e.pointerId) return;
    e.stopImmediatePropagation();
    const last = this.grab.samples[this.grab.samples.length - 1]!;
    this.finish(toss && e.timeStamp - last.time < 200);
  }

  private finish(toss: boolean) {
    const grab = this.grab;
    if (!grab) return;
    this.grab = null;
    const card = grab.card;
    card.element.classList.remove('card-held');
    if (grab.moved) {
      this.suppressed = card.element;
      setTimeout(() => { if (this.suppressed === card.element) this.suppressed = null; }, 0);
      const first = grab.samples[0]!, last = grab.samples[grab.samples.length - 1]!;
      const seconds = (last.time - first.time) / 1000;
      if (toss && seconds > .005) {
        card.vx = limit((last.x - first.x) / seconds, -1400, 1400);
        card.vy = limit((last.y - first.y) / seconds, -1400, 1400);
      }
    }
    if (card.element.hasPointerCapture(grab.pointer)) card.element.releasePointerCapture(grab.pointer);
    this.request();
  }

  private paint(card: Card) {
    card.element.style.setProperty('--card-x', card.x + 'px');
    card.element.style.setProperty('--card-y', card.y + 'px');
  }

  private clear(card: Card) {
    card.element.style.removeProperty('--card-x');
    card.element.style.removeProperty('--card-y');
    card.element.classList.remove('card-held');
  }

  private request() { if (this.spatial && !this.frame) this.frame = requestAnimationFrame(this.tick); }

  private readonly tick = (time: number) => {
    this.frame = 0;
    const dt = this.time ? limit((time - this.time) / 1000, .001, .04) : 1/60;
    this.time = time;
    for (const [element, card] of this.cards) {
      if (!element.isConnected) { this.cards.delete(element); continue; }
      if (this.grab?.card === card) continue;
      card.vx += (-3.8 * card.x - 2.7 * card.vx) * dt;
      card.vy += (-3.8 * card.y - 2.7 * card.vy) * dt;
      const x = card.x + card.vx * dt, y = card.y + card.vy * dt;
      card.x = limit(x, card.minX, card.maxX);
      card.y = limit(y, card.minY, card.maxY);
      if (x !== card.x) card.vx *= -.4;
      if (y !== card.y) card.vy *= -.4;
      if (Math.hypot(card.x, card.y, card.vx, card.vy) < .2) {
        this.clear(card);
        this.cards.delete(element);
      } else this.paint(card);
    }
    if (this.cards.size && !this.grab) this.request();
    if (!this.frame) this.time = 0;
  };
}
