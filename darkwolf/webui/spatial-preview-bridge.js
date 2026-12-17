// Synthetic data only. This file never accesses a user's browser tabs.
const sampleTabs = ['GitHub workspace', 'Figma prototype', 'Video studio', 'Web terminal', 'Field journal']
  .map((title, index) => ({id:`sample-${index}`, title, origin:`https://example${index}.test`,
    pinned:index === 0, group:index < 2 ? 'Projects' : 'Other'}));

function previewNotice(message) {
  const status = document.getElementById('action-status');
  if (status) status.textContent = message;
}

window.darkwolfPreview = {
  async getTabs() { return {tabs:sampleTabs}; },
  async getExtensions() {
    return {extensions:[{id:'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', name:'Darkwolf Native Probe (sample)',
      version:'0.1.0', state:'Enabled'}]};
  },
  async openExtension() {
    previewNotice('Extension details are available in the desktop app.');
    return {success:false};
  },
  async getPreview() { return {jpeg:[]}; },
  async activateTab(id) {
    const tab = sampleTabs.find(item => item.id === id);
    if (tab) previewNotice(`Sample selected: ${tab.title}. No live tab was opened.`);
    return {success:!!tab};
  },
  async openPage() {
    setTimeout(() => previewNotice('Navigation is available in the desktop app.'), 0);
    return {success:false};
  },
  async openTool() {
    setTimeout(() => previewNotice('Browser tools are available in the desktop app.'), 0);
    return {success:false};
  },
};
