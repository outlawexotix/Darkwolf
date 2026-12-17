interface AgentTab {
  id: string;
  title: string;
  origin: string;
}

interface AgentStatus {
  state: string;
  provider: string;
  endpoint: string;
  output: string;
  error: string;
}

interface AgentBridge {
  prepareAgent(ids: string[], provider: string, endpoint: string, model: string,
               key: string, useSavedKey: boolean, prompt: string): Promise<{
    success: boolean, reviewId: string, outboundText: string, error: string
  }>;
  approveAgent(reviewId: string): Promise<{success: boolean, error: string}>;
  getAgentStatus(): Promise<{status: AgentStatus}>;
  stopAgent(): Promise<{success: boolean}>;
  saveAgentCredential(provider: string, endpoint: string, key: string): Promise<{success: boolean}>;
  deleteAgentCredential(provider: string, endpoint: string): Promise<{success: boolean}>;
  startAgentPairing(ids: string[]): Promise<{
    success: boolean, descriptor: string, mcpCommand: string, error: string
  }>;
  getAgentProposal(): Promise<{paired: boolean, id: string, prompt: string}>;
  resolveAgentProposal(id: string, accepted: boolean): Promise<{success: boolean}>;
  stopAgentPairing(): Promise<{success: boolean}>;
}

const endpoints: Record<string, string> = {
  openai: 'https://api.openai.com/v1/chat/completions',
  anthropic: 'https://api.anthropic.com/v1/messages',
  'openai-compatible': '',
};

export class AgentPanel {
  private readonly dialog = document.querySelector<HTMLDialogElement>('#agent-dialog')!;
  private readonly form = document.querySelector<HTMLFormElement>('#agent-form')!;
  private readonly fields = document.querySelector<HTMLFieldSetElement>('#agent-fields')!;
  private readonly provider = document.querySelector<HTMLSelectElement>('#agent-provider')!;
  private readonly endpoint = document.querySelector<HTMLInputElement>('#agent-endpoint')!;
  private readonly model = document.querySelector<HTMLInputElement>('#agent-model')!;
  private readonly key = document.querySelector<HTMLInputElement>('#agent-key')!;
  private readonly useSaved = document.querySelector<HTMLInputElement>('#agent-use-saved')!;
  private readonly prompt = document.querySelector<HTMLTextAreaElement>('#agent-prompt')!;
  private readonly review = document.querySelector<HTMLElement>('#agent-review')!;
  private readonly result = document.querySelector<HTMLElement>('#agent-result')!;
  private readonly status = document.querySelector<HTMLElement>('#agent-status')!;
  private readonly stop = document.querySelector<HTMLButtonElement>('#stop-agent')!;
  private readonly approve = document.querySelector<HTMLButtonElement>('#approve-agent')!;
  private reviewId = '';
  private epoch = 0;
  private preparing: Promise<unknown>|null = null;
  private cleanup: Promise<void> = Promise.resolve();
  private timer: number|undefined;
  private pairTimer: number|undefined;
  private pairEpoch = 0;
  private pairId = '';
  private paired = false;
  private focused = true;
  private pairingDetails = '';
  private mcpCommand = '';
  private resolving = false;
  private credentialEpoch = 0;
  private pairPending: Promise<unknown>|null = null;
  private pairCleanup: Promise<void> = Promise.resolve();

  constructor(private readonly bridge: AgentBridge,
              private readonly tabs: () => AgentTab[]) {
    document.querySelector<HTMLButtonElement>('#open-agent')!.onclick = () => { void this.open(); };
    document.querySelector<HTMLButtonElement>('#close-agent')!.onclick = () => this.close();
    document.querySelector<HTMLButtonElement>('#cancel-review')!.onclick = () => { void this.reset(); };
    this.stop.onclick = () => { void this.reset(); };
    this.approve.onclick = () => { void this.send(); };
    document.querySelector<HTMLButtonElement>('#pair-agent')!.onclick = () => { void this.startPairing(); };
    document.querySelector<HTMLButtonElement>('#stop-pairing')!.onclick = () => { void this.endPairing(); };
    document.querySelector<HTMLButtonElement>('#select-pairing')!.onclick = () => {
      const details = document.querySelector<HTMLTextAreaElement>('#agent-pairing-details')!;
      details.focus();
      details.select();
    };
    document.querySelector<HTMLButtonElement>('#antigravity-config-button')!.onclick = () => {
      if (!this.paired || !this.mcpCommand) return;
      document.querySelector<HTMLElement>('#antigravity-config-panel')!.hidden = false;
      this.renderAntigravityConfig();
    };
    document.querySelector<HTMLButtonElement>('#select-antigravity-config')!.onclick = () => {
      const config = document.querySelector<HTMLTextAreaElement>('#antigravity-config')!;
      config.focus();
      config.select();
    };
    document.querySelector<HTMLButtonElement>('#accept-proposal')!.onclick = () => { void this.resolveProposal(true); };
    document.querySelector<HTMLButtonElement>('#decline-proposal')!.onclick = () => { void this.resolveProposal(false); };
    this.dialog.addEventListener('close', () => {
      ++this.credentialEpoch;
      this.key.value = '';
      this.useSaved.checked = false;
      this.key.disabled = false;
      this.prompt.value = '';
      this.model.value = '';
      if (this.provider.value === 'gemini') this.endpoint.value = '';
      void this.reset();
    });
    this.provider.onchange = () => {
      ++this.credentialEpoch;
      if (this.provider.value === 'gemini') this.model.value = '';
      this.endpoint.value = endpoints[this.provider.value] || '';
      this.endpoint.readOnly = this.provider.value !== 'openai-compatible';
      this.key.value = '';
      this.useSaved.checked = false;
      this.key.disabled = false;
    };
    this.model.oninput = () => {
      if (this.provider.value !== 'gemini') return;
      const model = this.model.value.trim();
      const endpoint = /^[A-Za-z0-9][A-Za-z0-9._-]{0,199}$/.test(model) ?
          `https://generativelanguage.googleapis.com/v1beta/models/${model}:streamGenerateContent?alt=sse` : '';
      if (endpoint !== this.endpoint.value) {
        ++this.credentialEpoch;
        this.endpoint.value = endpoint;
        this.key.value = '';
        this.useSaved.checked = false;
        this.key.disabled = false;
      }
    };
    this.endpoint.oninput = () => {
      ++this.credentialEpoch;
      this.key.value = '';
      this.useSaved.checked = false;
      this.key.disabled = false;
    };
    this.key.oninput = () => { ++this.credentialEpoch; };
    this.useSaved.onchange = () => {
      ++this.credentialEpoch;
      this.key.disabled = this.useSaved.checked;
      if (this.useSaved.checked) this.key.value = '';
    };
    document.querySelector<HTMLButtonElement>('#agent-save-key')!.onclick = () => {
      void this.credential(true);
    };
    document.querySelector<HTMLButtonElement>('#agent-delete-key')!.onclick = () => {
      void this.credential(false);
    };
    this.endpoint.readOnly = true;
    this.form.onsubmit = e => { e.preventDefault(); void this.prepare(); };
  }

  isOpen() { return this.dialog.open; }

  onWindowBlur() {
    this.focused = false;
    ++this.credentialEpoch;
    if (!this.paired && !this.pairPending) {
      this.close();
      return false;
    }
    document.querySelector<HTMLTextAreaElement>('#agent-pairing-details')!.value = '';
    document.querySelector<HTMLTextAreaElement>('#antigravity-config')!.value = '';
    this.key.value = '';
    this.useSaved.checked = false;
    this.key.disabled = false;
    this.prompt.value = '';
    this.model.value = '';
    if (this.provider.value === 'gemini') this.endpoint.value = '';
    void this.reset(false);
    return true;
  }

  onWindowFocus() {
    this.focused = true;
    if (this.paired) {
      document.querySelector<HTMLTextAreaElement>('#agent-pairing-details')!.value = this.pairingDetails;
      this.renderAntigravityConfig();
    }
  }

  private renderAntigravityConfig() {
    const panel = document.querySelector<HTMLElement>('#antigravity-config-panel')!;
    if (!this.paired || panel.hidden) return;
    document.querySelector<HTMLTextAreaElement>('#antigravity-config')!.value = JSON.stringify({
      mcpServers: {darkwolf: {command: this.mcpCommand,
        env: {DARKWOLF_MCP_PAIRING: this.pairingDetails}}},
    }, null, 2);
  }

  private selectedIds() {
    return Array.from(document.querySelectorAll<HTMLInputElement>('#agent-tabs input:checked'),
                      item => item.value);
  }

  private async startPairing() {
    const ids = this.selectedIds();
    if (ids.length !== 2) {
      this.status.textContent = 'Select two tabs to pair an external agent.';
      return;
    }
    const button = document.querySelector<HTMLButtonElement>('#pair-agent')!;
    button.disabled = true;
    const epoch = ++this.pairEpoch;
    const request = this.bridge.startAgentPairing(ids);
    this.pairPending = request;
    try {
      const reply = await request;
      if (epoch !== this.pairEpoch || !this.dialog.open) return;
      if (!reply.success) throw Error(reply.error || 'Unable to pair the agent.');
      this.paired = true;
      this.pairingDetails = reply.descriptor;
      this.mcpCommand = reply.mcpCommand;
      document.querySelector<HTMLElement>('#agent-pairing')!.hidden = false;
      document.querySelector<HTMLTextAreaElement>('#agent-pairing-details')!.value =
          this.focused ? reply.descriptor : '';
      document.querySelector<HTMLElement>('#pairing-status')!.textContent = 'Paired. No data is sent until you approve a request.';
      void this.pollProposal(epoch);
    } catch (error) {
      if (epoch === this.pairEpoch) {
        this.status.textContent = error instanceof Error ? error.message : 'Unable to pair the agent.';
        button.disabled = false;
      }
    } finally {
      if (this.pairPending === request) this.pairPending = null;
    }
  }

  private async pollProposal(epoch: number) {
    if (epoch !== this.pairEpoch || !this.paired || !this.dialog.open) return;
    try {
      const proposal = await this.bridge.getAgentProposal();
      if (epoch !== this.pairEpoch) return;
      if (!proposal.paired) { await this.endPairing(); return; }
      if (!proposal.id && this.pairId && !this.resolving) {
        this.pairId = '';
        document.querySelector<HTMLElement>('#agent-proposal')!.hidden = true;
        document.querySelector<HTMLElement>('#agent-proposal-text')!.textContent = '';
        document.querySelector<HTMLElement>('#pairing-status')!.textContent = 'The proposal expired.';
      }
      if (proposal.id && proposal.id !== this.pairId) {
        this.pairId = proposal.id;
        document.querySelector<HTMLElement>('#agent-proposal-text')!.textContent = proposal.prompt;
        document.querySelector<HTMLElement>('#agent-proposal')!.hidden = false;
      }
      document.querySelector<HTMLButtonElement>('#accept-proposal')!.disabled = this.fields.disabled;
      this.pairTimer = window.setTimeout(() => { void this.pollProposal(epoch); }, 1000);
    } catch {
      if (epoch === this.pairEpoch) await this.endPairing();
    }
  }

  private async resolveProposal(accepted: boolean) {
    const id = this.pairId;
    if (!id || this.resolving || (accepted && this.fields.disabled)) return;
    this.resolving = true;
    const epoch = this.pairEpoch;
    const text = document.querySelector<HTMLElement>('#agent-proposal-text')!.textContent || '';
    try {
      const reply = await this.bridge.resolveAgentProposal(id, accepted);
      if (epoch !== this.pairEpoch) return;
      if (reply.success && accepted) {
        this.prompt.value = text;
        this.status.textContent = 'Proposed task copied to the draft. Review it before preparing.';
      }
      this.pairId = '';
      document.querySelector<HTMLElement>('#agent-proposal')!.hidden = true;
      document.querySelector<HTMLElement>('#agent-proposal-text')!.textContent = '';
    } catch {
      document.querySelector<HTMLElement>('#pairing-status')!.textContent = 'Unable to resolve the proposal.';
    } finally {
      this.resolving = false;
    }
  }

  private async endPairing() {
    const epoch = ++this.pairEpoch;
    if (this.pairTimer !== undefined) window.clearTimeout(this.pairTimer);
    const pending = this.pairPending;
    const wasPaired = this.paired;
    this.paired = false;
    this.pairingDetails = '';
    this.mcpCommand = '';
    this.pairId = '';
    document.querySelector<HTMLElement>('#agent-pairing')!.hidden = true;
    document.querySelector<HTMLElement>('#agent-proposal')!.hidden = true;
    document.querySelector<HTMLElement>('#agent-proposal-text')!.textContent = '';
    document.querySelector<HTMLTextAreaElement>('#agent-pairing-details')!.value = '';
    document.querySelector<HTMLTextAreaElement>('#antigravity-config')!.value = '';
    document.querySelector<HTMLElement>('#antigravity-config-panel')!.hidden = true;
    const button = document.querySelector<HTMLButtonElement>('#pair-agent')!;
    button.disabled = true;
    const previous = this.pairCleanup;
    this.pairCleanup = (async () => {
      await previous;
      if (wasPaired || pending) {
        try { await this.bridge.stopAgentPairing(); } catch {}
        if (pending) {
          try { await pending; } catch {}
          try { await this.bridge.stopAgentPairing(); } catch {}
        }
      }
      if (epoch === this.pairEpoch) button.disabled = false;
    })();
    await this.pairCleanup;
  }

  private async credential(save: boolean) {
    const provider = this.provider.value;
    const endpoint = this.endpoint.value.trim();
    const key = this.key.value;
    const epoch = ++this.credentialEpoch;
    if (!endpoint || (save && (!key || this.useSaved.checked))) {
      this.status.textContent = save ? 'Enter an endpoint and a key to save.' : 'Enter an endpoint first.';
      return;
    }
    try {
      const reply = save ? await this.bridge.saveAgentCredential(provider, endpoint, key) :
          await this.bridge.deleteAgentCredential(provider, endpoint);
      if (epoch !== this.credentialEpoch || this.provider.value !== provider ||
          this.endpoint.value.trim() !== endpoint) return;
      if (reply.success && save && this.key.value === key) {
        this.key.value = '';
        this.useSaved.checked = true;
        this.key.disabled = true;
      }
      if (reply.success && !save) {
        this.useSaved.checked = false;
        this.key.disabled = false;
      }
      this.status.textContent = reply.success ?
          (save ? 'Key saved in Windows Credential Manager.' : 'Saved key removed.') :
          'Unable to change the saved key. Check the endpoint and key.';
    } catch {
      if (epoch === this.credentialEpoch) this.status.textContent = 'Unable to change the saved key.';
    }
  }

  close() {
    if (this.dialog.open) this.dialog.close();
  }

  private async open() {
    await this.cleanup;
    if (this.dialog.open) return;
    this.renderTabs();
    this.status.textContent = '';
    this.dialog.showModal();
  }

  private renderTabs() {
    const list = document.querySelector<HTMLElement>('#agent-tabs')!;
    list.replaceChildren();
    const tabs = this.tabs();
    if (!tabs.length) {
      list.textContent = 'Open web pages in this window, then return to the workspace.';
      return;
    }
    for (const tab of tabs) {
      const label = document.createElement('label');
      label.className = 'agent-tab';
      const check = document.createElement('input');
      check.type = 'checkbox';
      check.value = tab.id;
      const text = document.createElement('span');
      const title = document.createElement('strong');
      title.dir = 'auto';
      title.textContent = tab.title;
      const origin = document.createElement('bdi');
      origin.textContent = tab.origin;
      text.append(title, origin);
      label.append(check, text);
      list.append(label);
      check.onchange = () => {
        if (this.paired || this.pairPending) void this.endPairing();
        const checks = Array.from(list.querySelectorAll<HTMLInputElement>('input'));
        const full = checks.filter(item => item.checked).length >= 2;
        for (const item of checks) item.disabled = full && !item.checked;
      };
    }
  }

  private async prepare() {
    if (this.fields.disabled) return;
    const ids = this.selectedIds();
    if (ids.length !== 2) {
      this.status.textContent = 'Select two tabs to compare.';
      return;
    }
    if (this.provider.value !== 'openai-compatible' && !this.useSaved.checked && !this.key.value.trim()) {
      this.status.textContent = 'Enter an API key for this provider.';
      this.key.focus();
      return;
    }
    const epoch = ++this.epoch;
    if (this.timer !== undefined) window.clearTimeout(this.timer);
    this.result.hidden = true;
    document.querySelector<HTMLElement>('#agent-output')!.textContent = '';
    this.fields.disabled = true;
    this.stop.hidden = false;
    this.status.textContent = 'Preparing the request for review…';
    const request = this.bridge.prepareAgent(
        ids, this.provider.value, this.endpoint.value.trim(), this.model.value.trim(),
        this.key.value, this.useSaved.checked, this.prompt.value);
    this.preparing = request;
    this.key.value = '';
    try {
      const reply = await request;
      if (epoch !== this.epoch || !this.dialog.open) return;
      if (!reply.success) throw Error(reply.error || 'Unable to prepare the request.');
      this.reviewId = reply.reviewId;
      document.querySelector<HTMLElement>('#agent-destination')!.textContent =
          this.endpoint.value.trim();
      document.querySelector<HTMLElement>('#agent-outbound')!.textContent = reply.outboundText;
      this.review.hidden = false;
      this.status.textContent = 'Review the exact request before sending.';
      this.approve.focus();
      this.timer = window.setTimeout(() => { void this.pollReview(epoch); }, 1000);
    } catch (error) {
      if (epoch !== this.epoch) return;
      this.fields.disabled = false;
      this.stop.hidden = true;
      this.status.textContent = error instanceof Error ? error.message : 'Unable to prepare the request.';
    } finally {
      if (this.preparing === request) this.preparing = null;
    }
  }

  private async pollReview(epoch: number) {
    if (epoch !== this.epoch || !this.reviewId || !this.dialog.open) return;
    let error = 'The review is no longer available.';
    try {
      const {status} = await this.bridge.getAgentStatus();
      if (epoch !== this.epoch || !this.reviewId) return;
      if (status.state === 'review') {
        this.timer = window.setTimeout(() => { void this.pollReview(epoch); }, 1000);
        return;
      }
      error = status.error || error;
    } catch {}
    if (epoch !== this.epoch || !this.reviewId) return;
    await this.reset(false);
    if (epoch + 1 === this.epoch && this.dialog.open) this.status.textContent = error;
  }

  private async send() {
    if (!this.reviewId) return;
    const epoch = this.epoch;
    const id = this.reviewId;
    this.reviewId = '';
    this.approve.disabled = true;
    this.status.textContent = 'Sending the approved request…';
    try {
      const reply = await this.bridge.approveAgent(id);
      if (epoch !== this.epoch) return;
      if (!reply.success) throw Error(reply.error || 'The request could not be sent.');
      this.review.hidden = true;
      document.querySelector<HTMLElement>('#agent-outbound')!.textContent = '';
      void this.poll(epoch);
    } catch (error) {
      if (epoch !== this.epoch) return;
      this.review.hidden = true;
      document.querySelector<HTMLElement>('#agent-outbound')!.textContent = '';
      try { await this.bridge.stopAgent(); } catch {}
      if (epoch !== this.epoch) return;
      this.fields.disabled = false;
      this.stop.hidden = true;
      this.status.textContent = error instanceof Error ? error.message : 'Unable to send the request.';
    } finally {
      this.approve.disabled = false;
    }
  }

  private async poll(epoch: number) {
    if (epoch !== this.epoch || !this.dialog.open) return;
    try {
      const {status} = await this.bridge.getAgentStatus();
      if (epoch !== this.epoch || !this.dialog.open) return;
      if (status.output) {
        this.result.hidden = false;
        document.querySelector<HTMLElement>('#agent-output')!.textContent = status.output;
      } else if (status.state === 'stale' || status.state === 'failed' ||
                 status.state === 'stopped') {
        this.result.hidden = true;
        document.querySelector<HTMLElement>('#agent-output')!.textContent = '';
      }
      this.status.textContent = status.error || `${status.provider} · ${status.state}`;
      document.querySelector<HTMLElement>('#agent-indicator')!.textContent = this.status.textContent;
      if (status.state === 'running') {
        this.timer = window.setTimeout(() => { void this.poll(epoch); }, 750);
        return;
      }
      if (status.state === 'completed') {
        this.fields.disabled = false;
        this.stop.hidden = true;
        this.timer = window.setTimeout(() => { void this.poll(epoch); }, 2000);
        return;
      }
    } catch {
      if (epoch !== this.epoch) return;
      this.status.textContent = 'Unable to read agent status.';
    }
    this.fields.disabled = false;
    this.stop.hidden = true;
  }

  private async reset(endPairing = true) {
    if (endPairing) void this.endPairing();
    const epoch = ++this.epoch;
    if (this.timer !== undefined) window.clearTimeout(this.timer);
    this.reviewId = '';
    this.review.hidden = this.result.hidden = true;
    document.querySelector<HTMLElement>('#agent-outbound')!.textContent = '';
    document.querySelector<HTMLElement>('#agent-output')!.textContent = '';
    this.fields.disabled = true;
    this.stop.hidden = true;
    this.status.textContent = 'Stopped.';
    document.querySelector<HTMLElement>('#agent-indicator')!.textContent = 'Idle';
    const pending = this.preparing;
    const previous = this.cleanup;
    this.cleanup = (async () => {
      await previous;
      try { await this.bridge.stopAgent(); } catch {}
      if (pending) {
        try { await pending; } catch {}
        try { await this.bridge.stopAgent(); } catch {}
      }
      if (epoch === this.epoch) this.fields.disabled = false;
    })();
    await this.cleanup;
  }
}
