type Point = {x: number, y: number};
type Panel = {
  element: HTMLElement;
  handle: HTMLButtonElement;
  kind: 'center'|'navigation'|'agent'|'metrics';
  x: number;
  y: number;
  width: number;
  height: number;
  offset: Point;
  velocity: Point;
  target: Point;
  targetVelocity: Point;
  phaseOffset: number;
  angularVelocity: number;
};
type Drag = {
  panel: Panel;
  pointer: number;
  start: Point;
  origin: Point;
  samples: Array<Point & {time: number}>;
};

const clamp = (n: number, min: number, max: number) => Math.max(min, Math.min(max, n));
const point = (): Point => ({x: 0, y: 0});

/** Project the workspace panels onto an elliptical orbit and preserve drag momentum. */
export class FloatingPanels {
  private readonly panels: Panel[] = [];
  private readonly available = matchMedia('(min-width: 1051px) and (prefers-reduced-motion: no-preference) and (forced-colors: none)');
  private readonly controls = document.getElementById('floating-controls')!;
  private readonly toggle = document.getElementById('float-toggle') as HTMLButtonElement;
  private readonly pause = document.getElementById('orbit-pause') as HTMLButtonElement;
  private readonly resetButton = document.getElementById('reset-panels') as HTMLButtonElement;
  private readonly status = document.getElementById('panel-status')!;
  private readonly observer: ResizeObserver;
  private spatial = false;
  private enabled = false;
  private preferred = true;
  private paused = false;
  private phase = 0;
  private lastTime = 0;
  private frame = 0;
  private drag: Drag|null = null;
  private readonly hovered = new Set<HTMLElement>();
  private width = 0;
  private height = 0;

  constructor(private readonly layout: HTMLElement) {
    const definitions = [
      ['main', 'center', 'Browser workspace'],
      ['nav', 'navigation', 'Navigation'],
      ['.agent-panel', 'agent', 'Agent companion'],
      ['.metrics', 'metrics', 'Workspace metrics'],
    ] as const;
    for (const [selector, kind, label] of definitions) {
      const element = layout.querySelector<HTMLElement>(selector)!;
      const handle = document.createElement('button');
      handle.type = 'button';
      handle.className = 'panel-handle';
      handle.textContent = '⠿  ' + label;
      handle.title = 'Drag to move and toss. Use arrow keys to move, Shift and arrow keys to toss, or Home to reset.';
      handle.setAttribute('aria-label', 'Move ' + label);
      handle.hidden = true;
      element.prepend(handle);
      const panel: Panel = {element, handle, kind, x: 0, y: 0, width: 0, height: 0,
        offset: point(), velocity: point(), target: point(), targetVelocity: point(),
        phaseOffset: 0, angularVelocity: 0};
      this.panels.push(panel);
      handle.addEventListener('pointerdown', e => this.grab(panel, e));
      handle.addEventListener('pointermove', e => this.move(e));
      handle.addEventListener('pointerup', e => this.release(e, true));
      handle.addEventListener('pointercancel', e => this.release(e, false));
      handle.addEventListener('lostpointercapture', e => this.release(e, false));
      handle.addEventListener('keydown', e => this.keyMove(panel, e));
      element.addEventListener('focusin', () => this.request());
      element.addEventListener('focusout', () => this.request());
      element.addEventListener('pointerdown', () => this.request());
      element.addEventListener('pointerenter', e => {
        if (e.pointerType === 'mouse') { this.hovered.add(element); this.request(); }
      });
      element.addEventListener('pointerleave', () => { this.hovered.delete(element); this.request(); });
    }
    this.observer = new ResizeObserver(() => {
      if (this.enabled) { this.measure(); this.request(); }
    });
    this.observer.observe(layout);
    for (const panel of this.panels) this.observer.observe(panel.element);
    this.available.addEventListener('change', () => this.sync());
    this.toggle.addEventListener('click', () => {
      this.preferred = !this.preferred;
      this.sync();
      this.announce(this.enabled ? 'Floating panels enabled.' : 'Floating panels disabled.');
    });
    this.pause.addEventListener('click', () => {
      this.paused = !this.paused;
      this.lastTime = 0;
      this.updateControls();
      this.announce(this.paused ? 'Orbit paused. Panels can still be moved.' : 'Orbit resumed.');
      this.request();
    });
    this.resetButton.addEventListener('click', () => {
      this.reset();
      this.announce('Panels returned to their starting positions.');
    });
    window.addEventListener('blur', () => { if (this.drag) this.finishDrag(false); });
  }

  setSpatial(spatial: boolean) {
    if (this.spatial === spatial) return;
    this.spatial = spatial;
    this.sync();
  }

  private announce(message: string) { this.status.textContent = message; }

  private sync() {
    const enabled = this.spatial && this.available.matches && this.preferred;
    this.controls.hidden = !this.spatial || !this.available.matches;
    if (enabled !== this.enabled) {
      this.enabled = enabled;
      this.layout.classList.toggle('floating', enabled);
      if (!enabled) {
        this.hovered.clear();
        if (this.drag) this.finishDrag(false);
        cancelAnimationFrame(this.frame);
        this.frame = 0;
        this.lastTime = 0;
        for (const panel of this.panels) {
          panel.handle.hidden = true;
          panel.element.style.removeProperty('transform');
          panel.element.style.removeProperty('z-index');
        }
      } else {
        for (const panel of this.panels) panel.handle.hidden = false;
        this.reset();
      }
    }
    this.updateControls();
  }

  private updateControls() {
    this.toggle.setAttribute('aria-pressed', String(this.enabled));
    this.pause.setAttribute('aria-pressed', String(this.paused));
    this.pause.textContent = this.paused ? 'Resume orbit' : 'Pause orbit';
    this.pause.disabled = !this.enabled;
    this.resetButton.disabled = !this.enabled;
  }

  private measure() {
    this.width = this.layout.clientWidth;
    this.height = this.layout.clientHeight;
    for (const panel of this.panels) {
      panel.width = panel.element.offsetWidth;
      panel.height = panel.element.offsetHeight;
    }
  }

  private reset() {
    if (this.drag) this.finishDrag(false);
    this.phase = 0;
    this.lastTime = 0;
    for (const panel of this.panels) {
      panel.offset = point();
      panel.velocity = point();
      panel.targetVelocity = point();
      panel.phaseOffset = 0;
      panel.angularVelocity = 0;
    }
    this.measure();
    this.paint(0);
    this.request();
  }

  private request() {
    if (this.enabled && !this.frame) this.frame = requestAnimationFrame(this.tick);
  }

  private readonly tick = (time: number) => {
    this.frame = 0;
    if (!this.enabled) return;
    const dt = this.lastTime ? clamp((time - this.lastTime) / 1000, .001, .04) : 0;
    this.lastTime = time;
    const active = document.activeElement;
    const interacting = !!this.drag || this.hovered.size > 0 ||
      (!!active && this.layout.contains(active) && active.matches(':focus-visible'));
    if (!this.paused && !interacting) this.phase += dt * .19;
    for (const panel of this.panels) {
      if (this.drag?.panel === panel) continue;
      panel.phaseOffset += panel.angularVelocity * dt;
      panel.angularVelocity *= Math.exp(-1.4 * dt);
      if (Math.abs(panel.angularVelocity) < .005) panel.angularVelocity = 0;
    }
    this.paint(dt);
    const moving = this.panels.some(p => p.angularVelocity !== 0 ||
      Math.hypot(p.offset.x, p.offset.y) > .1 || Math.hypot(p.velocity.x, p.velocity.y) > .1);
    if ((!this.paused && !interacting) || moving || this.drag) this.request();
    else this.lastTime = 0;
  };

  private orbit(panel: Panel, phase = this.phase + panel.phaseOffset): Point {
    const cx = this.width / 2, cy = this.height / 2;
    if (panel.kind === 'center') {
      return {x: cx + Math.sin(phase * .7) * this.width * .018,
        y: cy + Math.sin(phase * .9) * this.height * .018};
    }
    const angle = phase + (panel.kind === 'navigation' ? Math.PI : panel.kind === 'agent' ? -1.05 : 1.05);
    const rx = Math.max(0, (this.width - panel.width) / 2 - 12);
    const ry = Math.max(0, (this.height - panel.height) / 2 - 10);
    // Flatten the sides of the projected orbit to leave room for the workspace.
    const side = Math.tanh(3 * Math.cos(angle)) / Math.tanh(3);
    return {x: cx + side * rx, y: cy + Math.sin(angle) * ry};
  }

  private fling(panel: Panel, velocity: Point) {
    const relative = {x: velocity.x - panel.targetVelocity.x, y: velocity.y - panel.targetVelocity.y};
    panel.angularVelocity = 0;
    if (panel.kind !== 'center') {
      const phase = this.phase + panel.phaseOffset, step = .005;
      const before = this.orbit(panel, phase - step), after = this.orbit(panel, phase + step);
      const tangent = {x: (after.x - before.x) / (2 * step), y: (after.y - before.y) / (2 * step)};
      const lengthSquared = tangent.x ** 2 + tangent.y ** 2;
      if (lengthSquared > 1) {
        panel.angularVelocity = clamp((relative.x * tangent.x + relative.y * tangent.y) / lengthSquared, -2.2, 2.2);
        relative.x -= tangent.x * panel.angularVelocity;
        relative.y -= tangent.y * panel.angularVelocity;
      }
    }
    panel.velocity = {x: clamp(relative.x, -1400, 1400), y: clamp(relative.y, -1400, 1400)};
  }

  private paint(dt: number) {
    for (const panel of this.panels) {
      const target = this.orbit(panel);
      if (dt) panel.targetVelocity = {x: (target.x - panel.target.x) / dt, y: (target.y - panel.target.y) / dt};
      panel.target = target;
      if (this.drag?.panel === panel) {
        panel.offset = {x: panel.x - target.x, y: panel.y - target.y};
      } else if (dt) {
        // A damped spring brings a tossed panel back to its moving orbit.
        for (const axis of ['x', 'y'] as const) {
          panel.velocity[axis] += (-3.8 * panel.offset[axis] - 2.7 * panel.velocity[axis]) * dt;
          panel.offset[axis] += panel.velocity[axis] * dt;
          if (Math.abs(panel.offset[axis]) < .05 && Math.abs(panel.velocity[axis]) < .05) {
            panel.offset[axis] = 0;
            panel.velocity[axis] = 0;
          }
        }
      }
      const halfW = panel.width / 2, halfH = panel.height / 2;
      for (const axis of ['x', 'y'] as const) {
        const half = axis === 'x' ? halfW : halfH;
        const size = axis === 'x' ? this.width : this.height;
        const desired = target[axis] + panel.offset[axis];
        const bounded = clamp(desired, half + 4, Math.max(half + 4, size - half - 4));
        if (bounded !== desired) {
          panel.offset[axis] = bounded - target[axis];
          if (this.drag?.panel !== panel) panel.velocity[axis] *= -.4;
        }
        panel[axis] = bounded;
      }
      const depth = clamp((panel.y - this.height / 2) / Math.max(1, this.height / 2), -1, 1);
      const yaw = clamp((panel.x - this.width / 2) / Math.max(1, this.width / 2), -1, 1) * -10;
      const z = panel.kind === 'center' ? 0 : depth * 60;
      const tilt = panel.kind === 'center' ? 0 : depth * -3;
      panel.element.style.transform = `translate3d(${panel.x - halfW}px,${panel.y - halfH}px,${z}px) rotateX(${tilt}deg) rotateY(${yaw}deg)`;
      const focused = panel.element.contains(document.activeElement);
      panel.element.style.zIndex = String(this.drag?.panel === panel ? 100 : focused ? 90 : panel.kind === 'center' ? 50 : Math.round(40 + depth * 18));
    }
  }

  private grab(panel: Panel, e: PointerEvent) {
    if (!this.enabled || this.drag || e.button !== 0) return;
    e.preventDefault();
    panel.handle.focus({preventScroll: true});
    panel.handle.setPointerCapture(e.pointerId);
    panel.velocity = point();
    panel.angularVelocity = 0;
    this.drag = {panel, pointer: e.pointerId, start: {x: e.clientX, y: e.clientY},
      origin: {x: panel.x, y: panel.y}, samples: [{x: e.clientX, y: e.clientY, time: e.timeStamp}]};
    panel.handle.classList.add('grabbing');
    this.request();
  }

  private move(e: PointerEvent) {
    const drag = this.drag;
    if (!drag || drag.pointer !== e.pointerId) return;
    const panel = drag.panel;
    panel.x = drag.origin.x + e.clientX - drag.start.x;
    panel.y = drag.origin.y + e.clientY - drag.start.y;
    drag.samples.push({x: e.clientX, y: e.clientY, time: e.timeStamp});
    while (drag.samples.length > 2 && e.timeStamp - drag.samples[1]!.time > 150) drag.samples.shift();
    drag.samples = drag.samples.slice(-12);
    this.paint(0);
    this.request();
  }

  private release(e: PointerEvent, toss: boolean) {
    if (!this.drag || this.drag.pointer !== e.pointerId) return;
    const last = this.drag.samples[this.drag.samples.length - 1]!;
    this.finishDrag(toss && e.timeStamp - last.time <= 200);
  }

  private finishDrag(toss: boolean) {
    const drag = this.drag;
    if (!drag) return;
    this.drag = null;
    const panel = drag.panel;
    panel.handle.classList.remove('grabbing');
    const first = drag.samples[0]!, last = drag.samples[drag.samples.length - 1]!;
    const seconds = (last.time - first.time) / 1000;
    if (toss && seconds > .005 && last.time - first.time <= 300) {
      this.fling(panel, {x: (last.x - first.x) / seconds, y: (last.y - first.y) / seconds});
    } else panel.velocity = point();
    if (panel.handle.hasPointerCapture(drag.pointer)) panel.handle.releasePointerCapture(drag.pointer);
    this.announce(toss ? 'Panel released.' : 'Panel movement cancelled.');
    this.request();
  }

  private keyMove(panel: Panel, e: KeyboardEvent) {
    if (!this.enabled) return;
    if (e.key === 'Home') {
      e.preventDefault();
      panel.offset = point();
      panel.velocity = point();
      panel.phaseOffset = 0;
      panel.angularVelocity = 0;
      this.announce('Panel returned to orbit.');
    } else {
      const direction = {ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1]}[e.key];
      if (!direction) return;
      e.preventDefault();
      const [dx, dy] = direction as [number, number];
      if (e.shiftKey) this.fling(panel, {x: dx * 800, y: dy * 800});
      else {
        panel.angularVelocity = 0;
        panel.offset.x += dx * 28;
        panel.offset.y += dy * 28;
        panel.velocity = point();
      }
    }
    this.paint(0);
    this.request();
  }
}
