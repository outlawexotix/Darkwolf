#ifndef DARKWOLF_BROWSER_AGENT_SESSION_H_
#define DARKWOLF_BROWSER_AGENT_SESSION_H_

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "content/public/browser/weak_document_ptr.h"
#include "darkwolf/browser/overview.mojom.h"
#include "url/gurl.h"

namespace content {
class WebContents;
class WebUI;
}

class BrowserWindowInterface;

namespace darkwolf {

// Revalidates the exact documents in the active workspace and normal window.
bool AreAgentDocumentsValid(content::WebUI& web_ui,
                            const std::vector<content::WeakDocumentPtr>& documents,
                            const std::vector<GURL>& urls,
                            bool require_active_window = true);

bool AreWindowAgentDocumentsValid(
    BrowserWindowInterface& window,
    content::WebContents* excluded_source,
    const std::vector<content::WeakDocumentPtr>& documents,
    const std::vector<GURL>& urls,
    bool require_active_window = true);

struct ConversationTurn {
  std::string role;
  std::string content;
};

// Token counts are populated only when the provider reports them.
struct AgentUsage {
  std::optional<int> input_tokens;
  std::optional<int> output_tokens;
};

// A workspace-scoped session. All document references are browser-owned and
// are checked again before every boundary crossing.
class AgentSession {
 public:
  using StatusCallback = base::RepeatingCallback<void(const mojom::AgentStatus&)>;

  explicit AgentSession(content::WebUI& web_ui);
  // Native browser controls share the same scoped review and document checks.
  explicit AgentSession(BrowserWindowInterface& window);
  ~AgentSession();

  static bool IsValidCredentialTarget(const std::string& provider,
                                      const std::string& endpoint);
  static bool IsValidApiKey(const std::string& key);
  static size_t CountPii(const std::string& text);
  static std::string RedactPii(const std::string& text);

  void SetStatusCallback(StatusCallback callback);

  void Prepare(std::vector<content::WeakDocumentPtr> documents,
               const std::string& provider,
               const std::string& endpoint,
               const std::string& model,
               const std::string& api_key,
               bool use_saved_key,
               const std::string& prompt,
               mojom::TabOverview::PrepareAgentCallback callback);
  void PrepareWithHistory(std::vector<content::WeakDocumentPtr> documents,
                          const std::string& provider,
                          const std::string& endpoint,
                          const std::string& model,
                          const std::string& api_key,
                          bool use_saved_key,
                          const std::string& prompt,
                          std::vector<ConversationTurn> history,
                          bool redact_pii,
                          bool allow_actions,
                          const std::string& oauth_account,
                          const std::string& google_project,
                          mojom::TabOverview::PrepareAgentCallback callback);
  void Approve(const std::string& review_id,
               mojom::TabOverview::ApproveAgentCallback callback);
  void SaveCredential(const std::string& provider, const std::string& endpoint,
                      const std::string& key,
                      mojom::TabOverview::SaveAgentCredentialCallback callback);
  void DeleteCredential(const std::string& provider, const std::string& endpoint,
                        mojom::TabOverview::DeleteAgentCredentialCallback callback);
  mojom::AgentStatusPtr GetStatus();
  AgentUsage GetUsage() const;
  // Redacted as configured and identical to the page text in the request review.
  const std::vector<std::string>& GetReviewedPages() const;
  void Stop();

 private:
  class Impl;
  std::unique_ptr<Impl> impl_;
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_AGENT_SESSION_H_
