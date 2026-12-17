#include "darkwolf/browser/darkwolf_ui.h"
#include "darkwolf/browser/agent_pairing.h"
#include "darkwolf/browser/agent_session.h"

#include <cstdint>
#include <map>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "base/feature_list.h"
#include "base/base_paths.h"
#include "base/command_line.h"
#include "base/files/file_path.h"
#include "base/path_service.h"
#include "base/process/launch.h"
#include "base/process/process.h"
#include "base/memory/raw_ref.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/utf_string_conversions.h"
#include "base/unguessable_token.h"
#include "chrome/browser/browser_process.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/tabs/tab_group_model.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "chrome/browser/ui/thumbnails/thumbnail_tab_helper.h"
#include "chrome/browser/ui/ui_features.h"
#include "chrome/common/pref_names.h"
#include "chrome/grit/darkwolf_resources.h"
#include "chrome/grit/darkwolf_resources_map.h"
#include "components/prefs/pref_service.h"
#include "components/tabs/public/tab_group.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/page_navigator.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/weak_document_ptr.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_ui.h"
#include "content/public/browser/web_ui_data_source.h"
#include "content/public/common/url_constants.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/browser/ui_util.h"
#include "extensions/common/extension.h"
#include "extensions/common/extension_set.h"
#include "darkwolf/browser/overview.mojom.h"
#include "mojo/public/cpp/bindings/receiver.h"
#include "ui/base/window_open_disposition.h"
#include "ui/webui/webui_util.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace darkwolf {
class DarkwolfUI::OverviewHandler final : public mojom::TabOverview {
 public:
  OverviewHandler(content::WebUI& web_ui,
                  mojo::PendingReceiver<mojom::TabOverview> receiver)
      : web_ui_(web_ui),
        agent_(web_ui),
        pairing_(web_ui),
        receiver_(this, std::move(receiver)) {}

 private:
  BrowserWindowInterface* Owner() {
    auto* source = web_ui_->GetWebContents();
    if (source->GetBrowserContext()->IsOffTheRecord() ||
        source->GetPrimaryMainFrame() != web_ui_->GetRenderFrameHost()) {
      return nullptr;
    }
    auto* tab = tabs::TabInterface::MaybeGetFromContents(source);
    auto* window = tab ? tab->GetBrowserWindowInterface() : nullptr;
    if (!window || window->GetType() != BrowserWindowInterface::TYPE_NORMAL ||
        !window->IsActive()) {
      return nullptr;
    }
    auto* strip = window->GetTabStripModel();
    return strip && strip->GetActiveWebContents() == source ? window : nullptr;
  }

  bool Eligible(content::WebContents* target) {
    auto* source = web_ui_->GetWebContents();
    if (!target || target == source ||
        target->GetBrowserContext() != source->GetBrowserContext()) {
      return false;
    }
    auto* frame = target->GetPrimaryMainFrame();
    return !frame->IsErrorDocument() &&
           frame->GetLastCommittedURL().SchemeIsHTTPOrHTTPS() &&
           !frame->GetLastCommittedOrigin().opaque();
  }

  void GetTabs(GetTabsCallback callback) override {
    documents_.clear();
    window_.reset();
    std::vector<mojom::TabSnapshotPtr> result;
    if (auto* owner = Owner()) {
      window_ = owner->GetWeakPtr();
      auto* strip = owner->GetTabStripModel();
      for (int i = 0; i < strip->count(); ++i) {
        auto* target = strip->GetWebContentsAt(i);
        if (!Eligible(target)) {
          continue;
        }
        auto* frame = target->GetPrimaryMainFrame();
        const auto id = base::UnguessableToken::Create().ToString();
        documents_.emplace(id, frame->GetWeakDocumentPtr());
        std::string group;
        if (auto key = strip->GetTabGroupForTab(i);
            key && strip->group_model() &&
            strip->group_model()->ContainsTabGroup(*key)) {
          auto* data = strip->group_model()->GetTabGroup(*key)->visual_data();
          if (data) {
            group = base::UTF16ToUTF8(data->title());
          }
        }
        result.push_back(mojom::TabSnapshot::New(
            id, base::UTF16ToUTF8(target->GetTitle()),
            frame->GetLastCommittedOrigin().Serialize(), strip->IsTabPinned(i),
            std::move(group)));
      }
    }
    std::move(callback).Run(std::move(result));
  }

  void ActivateTab(const std::string& id, ActivateTabCallback callback) override {
    auto* owner = Owner();
    const auto found = documents_.find(id);
    if (owner && owner == window_.get() && found != documents_.end()) {
      auto* frame = found->second.AsRenderFrameHostIfValid();
      auto* strip = owner->GetTabStripModel();
      for (int i = 0; frame && i < strip->count(); ++i) {
        auto* candidate = strip->GetWebContentsAt(i);
        if (Eligible(candidate) && candidate->GetPrimaryMainFrame() == frame &&
            web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation()) {
          documents_.clear();
          std::move(callback).Run(true);
          strip->ActivateTabAt(i);
          return;
        }
      }
    }
    std::move(callback).Run(false);
  }

  void GetPreview(const std::string& id, GetPreviewCallback callback) override {
    std::vector<uint8_t> jpeg;
    auto* owner = Owner();
    auto found = documents_.find(id);
    if (owner && owner == window_.get() && found != documents_.end() &&
        base::FeatureList::IsEnabled(features::kTabHoverCardImages) &&
        g_browser_process && g_browser_process->local_state() &&
        g_browser_process->local_state()->GetBoolean(prefs::kHoverCardImagesEnabled)) {
      auto* frame = found->second.AsRenderFrameHostIfValid();
      auto* strip = owner->GetTabStripModel();
      for (int i = 0; frame && i < strip->count(); ++i) {
        auto* candidate = strip->GetWebContentsAt(i);
        if (!Eligible(candidate) || candidate->GetPrimaryMainFrame() != frame) {
          continue;
        }
        if (auto* helper = ThumbnailTabHelper::From(strip->GetTabAtIndex(i))) {
          auto data = helper->thumbnail()->data();
          // Bound IPC size and use only Chromium's existing cached preview.
          if (data && data->data.size() <= 2 * 1024 * 1024) {
            jpeg = data->data;
          }
        }
        break;
      }
    }
    std::move(callback).Run(std::move(jpeg));
  }

  void Open(const GURL& url, base::OnceCallback<void(bool)> callback) {
    if (!url.is_valid() || !Owner() ||
        !web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation()) {
      std::move(callback).Run(false);
      return;
    }
    auto* source = web_ui_->GetWebContents();
    auto params = content::OpenURLParams::CreateBrowserInitiated(
        url, WindowOpenDisposition::kNewForegroundTab, ui::PAGE_TRANSITION_TYPED);
    auto* opened = source->OpenURL(params, {});
    std::move(callback).Run(opened != nullptr);
  }

  void OpenPage(const std::string& address, OpenPageCallback callback) override {
    if (address.size() > 8192) {
      std::move(callback).Run(false);
      return;
    }
    const GURL url(address);
    if (!url.SchemeIsHTTPOrHTTPS() || url.has_username() || url.has_password()) {
      std::move(callback).Run(false);
      return;
    }
    Open(url, std::move(callback));
  }

  void OpenTool(const std::string& tool, OpenToolCallback callback) override {
    if (tool == "updates") {
      base::FilePath directory;
      if (!Owner() || !web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation() ||
          !base::PathService::Get(base::DIR_EXE, &directory)) {
        std::move(callback).Run(false);
        return;
      }
      base::CommandLine command(directory.AppendASCII("darkwolf-updater.exe"));
      auto process = base::LaunchProcess(command, base::LaunchOptions());
      std::move(callback).Run(process.IsValid());
      return;
    }
    static constexpr std::pair<const char*, const char*> kTools[] = {
        {"history", "chrome://history/"},
        {"bookmarks", "chrome://bookmarks/"},
        {"settings", "chrome://settings/"},
        {"extensions", "chrome://extensions/"},
        {"extension-store", "https://chromewebstore.google.com/"},
    };
    for (const auto& [name, url] : kTools) {
      if (tool == name) {
        Open(GURL(url), std::move(callback));
        return;
      }
    }
    std::move(callback).Run(false);
  }

  void GetExtensions(GetExtensionsCallback callback) override {
    std::vector<mojom::ExtensionSnapshotPtr> result;
    if (Owner()) {
      auto* registry = extensions::ExtensionRegistry::Get(
          web_ui_->GetWebContents()->GetBrowserContext());
      if (registry) {
        auto add = [&result](const extensions::ExtensionSet& set,
                             const std::string& state) {
          for (const auto& extension : set) {
            if (result.size() >= 256) {
              break;
            }
            if (extensions::ui_util::ShouldDisplayInExtensionSettings(*extension)) {
              result.push_back(mojom::ExtensionSnapshot::New(
                  extension->id(), base::UTF16ToUTF8(
                      extensions::ui_util::GetFixupExtensionNameForUIDisplay(
                          extension->name())),
                  extension->GetVersionForDisplay(), state));
            }
          }
        };
        add(registry->enabled_extensions(), "Enabled");
        add(registry->disabled_extensions(), "Disabled");
        add(registry->blocklisted_extensions(), "Blocked");
        add(registry->terminated_extensions(), "Stopped");
      }
    }
    std::move(callback).Run(std::move(result));
  }

  void OpenExtension(const std::string& id,
                     OpenExtensionCallback callback) override {
    if (!Owner() || id.size() != 32 ||
        id.find_first_not_of("abcdefghijklmnop") != std::string::npos) {
      std::move(callback).Run(false);
      return;
    }
    auto* registry = extensions::ExtensionRegistry::Get(
        web_ui_->GetWebContents()->GetBrowserContext());
    const auto* extension = registry ? registry->GetInstalledExtension(id) : nullptr;
    if (!extension || !extensions::ui_util::ShouldDisplayInExtensionSettings(*extension)) {
      std::move(callback).Run(false);
      return;
    }
    Open(GURL("chrome://extensions/?id=" + extension->id()), std::move(callback));
  }

  void PrepareAgent(const std::vector<std::string>& ids,
                    const std::string& provider,
                    const std::string& endpoint,
                    const std::string& model,
                    const std::string& api_key,
                    bool use_saved_key,
                    const std::string& prompt,
                    PrepareAgentCallback callback) override {
    auto selected = SelectDocuments(ids);
    if (selected.size() != 2) {
      agent_.Stop();
      std::move(callback).Run(false, "", "", "Select two current tabs.");
      return;
    }
    agent_.Prepare(std::move(selected), provider, endpoint, model, api_key,
                   use_saved_key, prompt, std::move(callback));
  }

  std::vector<content::WeakDocumentPtr> SelectDocuments(
      const std::vector<std::string>& ids) {
    std::vector<content::WeakDocumentPtr> selected;
    auto* owner = Owner();
    if (!owner || owner != window_.get() || ids.size() != 2 || ids[0] == ids[1] ||
        !web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation()) {
      return selected;
    }
    for (const auto& id : ids) {
      auto found = documents_.find(id);
      if (found == documents_.end()) return {};
      selected.push_back(found->second);
    }
    return selected;
  }

  void SaveAgentCredential(const std::string& provider, const std::string& endpoint,
                           const std::string& key,
                           SaveAgentCredentialCallback callback) override {
    if (!Owner() || !web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation()) {
      std::move(callback).Run(false);
      return;
    }
    agent_.SaveCredential(provider, endpoint, key, std::move(callback));
  }

  void DeleteAgentCredential(const std::string& provider, const std::string& endpoint,
                             DeleteAgentCredentialCallback callback) override {
    if (!Owner() || !web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation()) {
      std::move(callback).Run(false);
      return;
    }
    agent_.DeleteCredential(provider, endpoint, std::move(callback));
  }

  void StartAgentPairing(const std::vector<std::string>& ids,
                         StartAgentPairingCallback callback) override {
    base::FilePath executable_dir;
    if (!base::PathService::Get(base::DIR_EXE, &executable_dir)) {
      pairing_.Stop();
      std::move(callback).Run(false, "", "", "Unable to locate the MCP helper.");
      return;
    }
    auto selected = SelectDocuments(ids);
    std::string descriptor;
    if (selected.size() != 2 || !pairing_.Start(std::move(selected), descriptor)) {
      pairing_.Stop();
      std::move(callback).Run(false, "", "", "Select two current tabs and try again.");
      return;
    }
    const auto helper = executable_dir.AppendASCII("plugins").AppendASCII("mcp")
        .AppendASCII("darkwolf-mcp.exe");
    std::move(callback).Run(true, descriptor, helper.AsUTF8Unsafe(), "");
  }

  void GetAgentProposal(GetAgentProposalCallback callback) override {
    std::string id;
    std::string prompt;
    // Pairing may survive OS focus loss. The pairing object still checks the
    // selected tab and documents, and decisions require an active window.
    bool paired = pairing_.GetProposal(id, prompt);
    std::move(callback).Run(paired, id, prompt);
  }

  void ResolveAgentProposal(const std::string& id, bool accepted,
                            ResolveAgentProposalCallback callback) override {
    if (!Owner() || !web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation()) {
      pairing_.Stop();
      std::move(callback).Run(false);
      return;
    }
    std::move(callback).Run(pairing_.Resolve(id, accepted));
  }

  void StopAgentPairing(StopAgentPairingCallback callback) override {
    pairing_.Stop();
    std::move(callback).Run(true);
  }

  void ApproveAgent(const std::string& review_id,
                    ApproveAgentCallback callback) override {
    if (!Owner() || !web_ui_->GetRenderFrameHost()->ConsumeTransientUserActivation()) {
      agent_.Stop();
      std::move(callback).Run(false, "Approval requires the active workspace.");
      return;
    }
    agent_.Approve(review_id, std::move(callback));
  }

  void GetAgentStatus(GetAgentStatusCallback callback) override {
    if (!Owner()) {
      std::move(callback).Run(mojom::AgentStatus::New("stopped", "", "", "", "Workspace is inactive."));
      return;
    }
    std::move(callback).Run(agent_.GetStatus());
  }

  void StopAgent(StopAgentCallback callback) override {
    agent_.Stop();
    std::move(callback).Run(true);
  }

  const raw_ref<content::WebUI> web_ui_;
  base::WeakPtr<BrowserWindowInterface> window_;
  std::map<std::string, content::WeakDocumentPtr> documents_;
  AgentSession agent_;
  AgentPairing pairing_;
  mojo::Receiver<mojom::TabOverview> receiver_;
};

WEB_UI_CONTROLLER_TYPE_IMPL(DarkwolfUI)

DarkwolfUIConfig::DarkwolfUIConfig()
    : DefaultWebUIConfig(content::kChromeUIScheme, "darkwolf") {}

bool DarkwolfUIConfig::IsWebUIEnabled(content::BrowserContext* context) {
  return !context->IsOffTheRecord();
}

DarkwolfUI::DarkwolfUI(content::WebUI* web_ui)
    : ui::MojoWebUIController(web_ui) {
  auto* source = content::WebUIDataSource::CreateAndAdd(
      web_ui->GetWebContents()->GetBrowserContext(), "darkwolf");
  webui::SetupWebUIDataSource(source, kDarkwolfResources,
                             IDR_DARKWOLF_INDEX_HTML);
}

DarkwolfUI::~DarkwolfUI() = default;

void DarkwolfUI::BindInterface(
    mojo::PendingReceiver<mojom::TabOverview> receiver) {
  handler_ = std::make_unique<OverviewHandler>(*web_ui(), std::move(receiver));
}

}  // namespace darkwolf
