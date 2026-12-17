#ifndef DARKWOLF_BROWSER_AGENT_SESSION_H_
#define DARKWOLF_BROWSER_AGENT_SESSION_H_

#include <memory>
#include <string>
#include <vector>

#include "content/public/browser/weak_document_ptr.h"
#include "darkwolf/browser/overview.mojom.h"
#include "url/gurl.h"

namespace content {
class WebUI;
}

class BrowserWindowInterface;

namespace darkwolf {

// Revalidates the exact documents in the active workspace and normal window.
bool AreAgentDocumentsValid(content::WebUI& web_ui,
                            const std::vector<content::WeakDocumentPtr>& documents,
                            const std::vector<GURL>& urls,
                            bool require_active_window = true);

// A workspace-scoped session. All document references are browser-owned and
// are checked again before every boundary crossing.
class AgentSession {
 public:
  explicit AgentSession(content::WebUI& web_ui);
  // Native browser controls share the same scoped review and document checks.
  explicit AgentSession(BrowserWindowInterface& window);
  ~AgentSession();

  static bool IsValidCredentialTarget(const std::string& provider,
                                      const std::string& endpoint);
  static bool IsValidApiKey(const std::string& key);

  void Prepare(std::vector<content::WeakDocumentPtr> documents,
               const std::string& provider,
               const std::string& endpoint,
               const std::string& model,
               const std::string& api_key,
               bool use_saved_key,
               const std::string& prompt,
               mojom::TabOverview::PrepareAgentCallback callback);
  void Approve(const std::string& review_id,
               mojom::TabOverview::ApproveAgentCallback callback);
  void SaveCredential(const std::string& provider, const std::string& endpoint,
                      const std::string& key,
                      mojom::TabOverview::SaveAgentCredentialCallback callback);
  void DeleteCredential(const std::string& provider, const std::string& endpoint,
                        mojom::TabOverview::DeleteAgentCredentialCallback callback);
  mojom::AgentStatusPtr GetStatus();
  void Stop();

 private:
  class Impl;
  std::unique_ptr<Impl> impl_;
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_AGENT_SESSION_H_
